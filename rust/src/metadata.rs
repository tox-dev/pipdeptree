use std::collections::{BTreeMap, BTreeSet, HashMap};

use rayon::prelude::*;
use rustc_hash::FxHashSet as HashSet;
use serde::Serialize;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use std::sync::OnceLock;

use pep508_rs::pep440_rs::Version;
use pep508_rs::{Pep508Error, Pep508Url, Requirement};

use crate::Error;
use crate::marker::split_requirement;
use crate::process::ProcessRunner;

mod direct_url;
mod editable;
mod vcs;

use direct_url::{DirectInfo, DirectUrl};
use editable::{EggLinks, file_url_to_path};
pub use vcs::reset_caches as reset_vcs_caches;

const MAX_LICENSE_NAME: usize = 64;
// An installed name and version form the .dist-info directory name, which common file systems cap
// at 255 bytes, so a package installed on one of them stays within this limit.
const MAX_IDENTITY_LENGTH: usize = 255;
const ARCHIVE_SUFFIXES: [&str; 5] = ["egg", "pyz", "pyzw", "whl", "zip"];
// pip takes a requirements line that ends in one of these for the path of a local archive before it
// reads the line as a requirement, and installs the file of that name from its working directory.
const PIP_ARCHIVE_SUFFIXES: [&str; 12] = [
    ".zip",
    ".whl",
    ".tar",
    ".tgz",
    ".tbz",
    ".txz",
    ".tlz",
    ".tar.gz",
    ".tar.bz2",
    ".tar.xz",
    ".tar.lz",
    ".tar.lzma",
];

#[derive(Debug)]
pub struct Package {
    pub name: String,
    pub key: String,
    pub version: String,
    pub requires: Vec<String>,
    metadata: Headers,
    metadata_dir: Option<PathBuf>,
    legacy_editable: Option<PathBuf>,
    size: OnceLock<u64>,
    frozen: OnceLock<String>,
    license: OnceLock<String>,
}

#[derive(Debug)]
pub struct DiscoveryWarning {
    pub message: String,
    pub failure: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResolvedDeclaration {
    pub requirement_text: String,
    pub dependency_specifier: String,
    pub requirement_condition: Option<String>,
    pub dependency_extras: Vec<String>,
    pub required_for_parent_extras: Vec<String>,
    pub required_without_parent_extras: bool,
}

#[derive(Clone, Debug)]
pub struct ResolvedEdge {
    pub child: String,
    pub declaration: Option<ResolvedDeclaration>,
}

// The common currency of every package source (installed environment, lock file, index resolve):
// the packages to render plus any environment-level warnings gathered while finding them.
#[derive(Debug)]
pub struct Discovered {
    pub packages: Vec<Package>,
    pub warnings: Vec<DiscoveryWarning>,
    pub resolved_edges: Option<HashMap<String, Vec<ResolvedEdge>>>,
}

impl Discovered {
    pub const fn new(packages: Vec<Package>) -> Self {
        Self {
            packages,
            warnings: Vec::new(),
            resolved_edges: None,
        }
    }
}

#[derive(Debug)]
struct Header {
    name: String,
    values: Vec<String>,
}

#[derive(Debug, Default)]
struct Headers(Vec<Header>);

impl Package {
    // A package resolved from a lock file or index has no on-disk dist-info: metadata() and
    // license() therefore report N/A.
    pub fn synthetic(name: &str, version: &str, requires: &[String]) -> Result<Self, Error> {
        if let Some(field) = oversized_identity(name, version) {
            return Err(Error::message(format!(
                "package '{field}' is longer than {MAX_IDENTITY_LENGTH} bytes"
            )));
        }
        let name = printable(name);
        Ok(Self {
            key: canonicalize_name(&name),
            name,
            version: printable(version),
            requires: requires
                .iter()
                .map(|requirement| printable(requirement))
                .collect(),
            metadata: Headers::default(),
            metadata_dir: None,
            legacy_editable: None,
            size: OnceLock::new(),
            frozen: OnceLock::new(),
            license: OnceLock::new(),
        })
    }

    pub fn metadata(&self, field: &str) -> Vec<String> {
        if field.eq_ignore_ascii_case("license") {
            // license() wraps its value in one pair of parentheses; a value of its own (such as
            // "GPL v3 (GPLv3+)") keeps the parentheses it carries.
            let license = self.license();
            let value = license
                .strip_circumfix('(', ')')
                .unwrap_or(&license)
                .to_string();
            return vec![if value.to_ascii_lowercase().contains("license") {
                value
            } else {
                format!("{value} License")
            }];
        }
        // The stored header names are lowercased at parse time; lowercase the caller's field once
        // so the lookup compares bytes directly rather than case-insensitively per header.
        self.metadata
            .get_all(&field.to_ascii_lowercase())
            .map_or_else(|| vec!["N/A".to_string()], ToOwned::to_owned)
    }

    pub fn license(&self) -> String {
        self.license.get_or_init(|| self.compute_license()).clone()
    }

    fn compute_license(&self) -> String {
        if let Some(value) = self
            .metadata
            .first("license-expression")
            .filter(|value| !value.is_empty())
        {
            return format!("({value})");
        }
        let licenses = self
            .metadata
            .get_all("classifier")
            .into_iter()
            .flatten()
            .filter(|value| value.starts_with("License"))
            .map(|value| value.rsplit(":: ").next().unwrap_or(value))
            .collect::<Vec<_>>();
        if !licenses.is_empty() {
            return format!("({})", licenses.join(", "));
        }
        // The License field predates License-Expression and stays valid metadata, but it is free
        // text and some projects paste the whole license into it. Folding joins its continuation
        // lines into one value, so only an identifier-length one names a license.
        self.metadata
            .first("license")
            .filter(|value| !value.is_empty() && value.chars().count() <= MAX_LICENSE_NAME)
            .map_or_else(|| "(N/A)".to_string(), |value| format!("({value})"))
    }

    // Comparing versions pads the shorter release with zeros, so sorting and ranking a long
    // specifier list grows with the square of its length.
    pub fn requires_python(&self) -> Option<&str> {
        match self.metadata.get_all("requires-python") {
            Some([value]) if value.len() <= MAX_REQUIREMENT_LENGTH => Some(value),
            _ => None,
        }
    }

    pub fn size(&self) -> u64 {
        *self.size.get_or_init(|| self.compute_size())
    }

    pub fn frozen(&self, processes: &dyn ProcessRunner) -> String {
        self.frozen
            .get_or_init(|| self.compute_frozen(processes))
            .clone()
    }

    fn compute_frozen(&self, processes: &dyn ProcessRunner) -> String {
        let Some(metadata_dir) = &self.metadata_dir else {
            return self.regular_specifier();
        };
        if let Ok(content) = read_bounded(&metadata_dir.join("direct_url.json"))
            && let Ok(direct) = DirectUrl::parse(&content)
        {
            if direct.editable() {
                if let Some(location) = file_url_to_path(&direct.url) {
                    return vcs::editable_requirement(
                        processes,
                        &location,
                        &requirement_text(&self.name),
                        &requirement_text(&self.version),
                    );
                }
            } else {
                return self.direct_specifier(&direct);
            }
        }
        if let Some(location) = &self.legacy_editable {
            return vcs::editable_requirement(
                processes,
                location,
                &requirement_text(&self.name),
                &requirement_text(&self.version),
            );
        }
        self.regular_specifier()
    }

    fn direct_specifier(&self, direct: &DirectUrl) -> String {
        let mut url = String::new();
        match &direct.info {
            DirectInfo::Vcs(info) => {
                url.push_str(&info.vcs);
                url.push('+');
                url.push_str(&direct.redacted_url());
                if let Some(commit) = info.reference() {
                    url.push('@');
                    url.push_str(commit);
                }
            }
            DirectInfo::Archive(info) => {
                url.push_str(&direct.redacted_url());
                if let Some(hash) = info.hash_fragment() {
                    url.push('#');
                    url.push_str(&hash);
                }
            }
            DirectInfo::Directory { .. } => url.push_str(&direct.redacted_url()),
        }
        if let Some(subdirectory) = &direct.subdirectory {
            url.push(if url.contains('#') { '&' } else { '#' });
            url.push_str("subdirectory=");
            url.push_str(subdirectory);
            // pip reads the subdirectory literally, so terminate its value before the newline.
            if subdirectory.ends_with('\\') {
                url.push('&');
            }
        }
        format!(
            "{} @ {}",
            requirement_text(&self.name),
            requirement_url(&url)
        )
    }

    fn regular_specifier(&self) -> String {
        let name = requirement_text(&self.name);
        let version = pinned_version(&self.version);
        if Version::from_str(&version).is_ok() {
            format!("{name}=={version}")
        } else {
            format!("{name}==={version}")
        }
    }

    fn from_metadata(
        metadata_dir: Option<PathBuf>,
        metadata_file: &Path,
        retained_fields: &HashSet<String>,
    ) -> Result<Option<Self>, Error> {
        let mut metadata = Headers::parse_selected(&read_headers(metadata_file)?, retained_fields);
        let Some(name) = metadata.first("name").map(ToOwned::to_owned) else {
            return Ok(None);
        };
        let version = metadata.first("version").unwrap_or("").to_string();
        if oversized_identity(&name, &version).is_some() {
            return Ok(None);
        }
        let requires = metadata
            .get_all("requires-dist")
            .map_or_default(<[String]>::to_vec);
        metadata.retain(retained_fields);
        Ok(Some(Self {
            key: canonicalize_name(&name),
            name,
            version,
            requires,
            metadata,
            metadata_dir,
            legacy_editable: None,
            size: OnceLock::new(),
            frozen: OnceLock::new(),
            license: OnceLock::new(),
        }))
    }

    fn compute_size(&self) -> u64 {
        let Some(metadata_dir) = &self.metadata_dir else {
            return 0;
        };
        let site = metadata_dir.parent().unwrap_or(metadata_dir);
        let Ok(record) = read_bounded(&metadata_dir.join("RECORD")) else {
            return 0;
        };
        // RECORD rows come from whoever built the distribution, so a row counts only when it
        // resolves to a regular file inside the installation. pip records console scripts and data
        // files relative to the site directory (`../../../bin/demo`), so the boundary is the prefix
        // that holds the site directory. A Nix profile can link to the same dist-info in a
        // separate installation, but a link must never widen the prefix to an ancestor.
        let location = site.canonicalize().ok();
        let prefix = location.as_deref().map(Self::installation_prefix);
        let linked = metadata_dir.canonicalize().ok();
        let linked_prefix = linked
            .as_deref()
            .filter(|directory| directory.file_name() == metadata_dir.file_name())
            .and_then(Path::parent)
            .map(Self::installation_prefix)
            .filter(|linked| prefix.is_some_and(|prefix| !prefix.starts_with(linked)));
        let inside = |path: &Path| {
            prefix
                .into_iter()
                .chain(linked_prefix)
                .any(|root| path.starts_with(root))
        };
        // A distribution has far fewer directories than files: resolve each directory once and
        // resolve a file on its own only when it is a link.
        let mut directories = HashMap::<PathBuf, Option<PathBuf>>::new();
        let mut link_sizes = HashMap::new();
        let site = std::path::absolute(site).ok();
        let record_prefix = site.as_deref().map(Self::installation_prefix);
        csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(record.as_bytes())
            .records()
            .filter_map(Result::ok)
            .filter_map(|row| {
                let path =
                    Self::record_path(site.as_deref()?, record_prefix?, Path::new(row.get(0)?))?;
                let parent = path.parent()?;
                if !directories.contains_key(parent) {
                    let resolved = parent
                        .canonicalize()
                        .ok()
                        .filter(|directory| inside(directory));
                    directories.insert(parent.to_path_buf(), resolved);
                }
                let file = directories[parent].as_ref()?.join(path.file_name()?);
                let metadata = fs::symlink_metadata(&file).ok()?;
                if !metadata.is_symlink() {
                    return metadata.is_file().then_some(metadata.len());
                }
                *link_sizes.entry(file).or_insert_with_key(|link| {
                    let target = link.canonicalize().ok().filter(|target| inside(target))?;
                    let target = fs::metadata(target).ok()?;
                    target.is_file().then_some(target.len())
                })
            })
            .sum()
    }

    // pip uses leading .. for scripts. Resolve those against the known site before any
    // filesystem lookup, so a row cannot leave the prefix and come back through another path.
    fn record_path(site: &Path, prefix: &Path, row: &Path) -> Option<PathBuf> {
        let (mut base, relative) = if row.is_absolute() {
            (prefix, row.strip_prefix(prefix).ok()?)
        } else {
            (site, row)
        };
        let mut components = relative.components();
        while components.as_path().starts_with("..") && base != prefix {
            base = base.parent()?;
            components.next();
        }
        components
            .clone()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
            .then(|| base.join(components.as_path()))
    }

    // lib/pythonX.Y/site-packages (POSIX, Debian dist-packages, PyPy, macOS user site),
    // Lib/site-packages (Windows) and PythonXY/site-packages (Windows user site); any other
    // directory, such as a --target install, is its own prefix.
    fn installation_prefix(site: &Path) -> &Path {
        let [own, parent, grandparent] = [0, 1, 2].map(|level| {
            site.ancestors()
                .nth(level)
                .and_then(Path::file_name)
                .map_or_default(|name| name.to_string_lossy().to_ascii_lowercase())
        });
        let levels = if !matches!(own.as_str(), "site-packages" | "dist-packages") {
            0
        } else if (parent.starts_with("python") || parent.starts_with("pypy"))
            && grandparent.starts_with("lib")
        {
            3
        } else if parent == "lib" {
            2
        } else {
            usize::from(parent.starts_with("python"))
        };
        site.ancestors()
            .nth(levels)
            .expect("every matched name has a parent directory")
    }
}

impl Headers {
    fn parse_selected(content: &str, retained_fields: &HashSet<String>) -> Self {
        let mut headers: Vec<Header> = Vec::new();
        let mut current: Option<(usize, usize)> = None;
        // read_headers already stops at the body separator, so every line here is a header.
        for line in content.lines() {
            if line.starts_with([' ', '\t']) {
                if let Some((header, index)) = current {
                    let value = &mut headers[header].values[index];
                    value.push(' ');
                    value.push_str(&printable(line.trim()));
                }
                continue;
            }
            let Some((key, value)) = line.split_once(':') else {
                current = None;
                continue;
            };
            let key = key.to_ascii_lowercase();
            if !matches!(
                key.as_str(),
                "name" | "provides-extra" | "requires-dist" | "version"
            ) && !retained_fields.contains(&key)
            {
                current = None;
                continue;
            }
            let position = headers
                .iter()
                .position(|header| header.name == key)
                .unwrap_or_else(|| {
                    headers.push(Header {
                        name: key,
                        values: Vec::new(),
                    });
                    headers.len() - 1
                });
            headers[position].values.push(printable(value.trim()));
            current = Some((position, headers[position].values.len() - 1));
        }
        Self(headers)
    }

    fn first(&self, field: &str) -> Option<&str> {
        self.get_all(field)
            .and_then(|values| values.first())
            .map(String::as_str)
    }

    fn get_all(&self, field: &str) -> Option<&[String]> {
        self.0
            .iter()
            .find(|header| header.name == field)
            .map(|header| header.values.as_slice())
    }

    fn retain(&mut self, fields: &HashSet<String>) {
        self.0.retain(|header| fields.contains(&header.name));
    }
}

pub fn discover_selected(
    paths: &[PathBuf],
    metadata_fields: &[String],
    summary: bool,
) -> Result<Discovered, Error> {
    let mut retained_fields = metadata_fields
        .iter()
        .filter(|field| !field.eq_ignore_ascii_case("license"))
        .map(|field| field.to_ascii_lowercase())
        .collect::<HashSet<_>>();
    if summary
        || metadata_fields
            .iter()
            .any(|field| field.eq_ignore_ascii_case("license"))
    {
        retained_fields.extend([
            "classifier".to_string(),
            "license".to_string(),
            "license-expression".to_string(),
        ]);
    }
    if summary {
        retained_fields.insert("requires-python".to_string());
    }
    discover_with_fields(paths, &retained_fields)
}

fn discover_with_fields(
    paths: &[PathBuf],
    retained_fields: &HashSet<String>,
) -> Result<Discovered, Error> {
    let search_paths: Result<Vec<_>, _> = paths
        .iter()
        .map(|path| {
            if path.is_empty() {
                std::env::current_dir()
            } else {
                Ok(path.clone())
            }
        })
        .collect();
    let search_paths = search_paths?;
    let mut legacy_editables = EggLinks::new(search_paths.len());
    let mut invalid_paths = BTreeSet::new();
    let mut duplicates = BTreeMap::<PathBuf, Vec<(String, String, String, PathBuf)>>::new();
    let mut seen = BTreeMap::<String, (String, PathBuf)>::new();
    let mut archive_paths = BTreeSet::new();
    // Walking directories is cheap; reading and parsing each METADATA dominates discovery. Collect
    // the entries sequentially (preserving search-path and directory order for a deterministic
    // dedup), parse them across cores, then fold the results back in the same order.
    let mut candidates = Vec::new();
    let mut files = HashMap::new();
    let mut sources = Vec::new();
    for (search, path) in search_paths.iter().enumerate() {
        let Ok(entries) = fs::read_dir(path) else {
            // Nonexistent sys.path entries are routine; a file (zipped egg, zipapp) held
            // packages the old importlib-based discovery listed, so losing it deserves a warning.
            if is_archive(path) {
                archive_paths.insert(path.clone());
            }
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            match classify(&entry.path()) {
                Some(Found::EggLink) => legacy_editables.insert(search, &entry.path()),
                Some(Found::Metadata(file, directory)) => {
                    let Ok(identity) = metadata_identity(&file) else {
                        invalid_paths.insert(path.clone());
                        continue;
                    };
                    let index = files.entry(identity).or_insert_with(|| {
                        let index = sources.len();
                        sources.push((file, directory));
                        index
                    });
                    candidates.push((search, *index));
                }
                None => {}
            }
        }
    }
    let mut parsed = sources
        .into_par_iter()
        .map(|(file, directory)| {
            Package::from_metadata(directory, &file, retained_fields)
                .ok()
                .flatten()
        })
        .collect::<Vec<_>>();
    let mut selected = Vec::new();
    for (search, index) in candidates {
        let path = &search_paths[search];
        let Some(package) = &parsed[index] else {
            invalid_paths.insert(path.clone());
            continue;
        };
        if let Some((version, first_path)) = seen.get(&package.key) {
            duplicates.entry(path.clone()).or_default().push((
                package.name.clone(),
                package.version.clone(),
                version.clone(),
                first_path.clone(),
            ));
        } else {
            seen.insert(package.key.clone(), (package.version.clone(), path.clone()));
            selected.push(index);
        }
    }
    let mut packages = selected
        .into_iter()
        .filter_map(|index| parsed[index].take())
        .collect::<Vec<_>>();
    for package in &mut packages {
        package.legacy_editable = package
            .metadata_dir
            .as_deref()
            .and_then(|metadata_dir| legacy_editables.find(&package.name, metadata_dir))
            .cloned();
    }
    Ok(Discovered {
        packages,
        warnings: path_warnings(&archive_paths, &invalid_paths, duplicates),
        resolved_edges: None,
    })
}

// Windows puts the console-script launcher itself on sys.path[0] (a zip appended to an .exe), and it
// never holds installed distributions; only a recognized archive suffix is worth warning about.
fn is_archive(path: &Path) -> bool {
    path.extension().is_some_and(|suffix| {
        ARCHIVE_SUFFIXES
            .iter()
            .any(|known| suffix.eq_ignore_ascii_case(known))
    }) && path.is_file()
}

enum Found {
    EggLink,
    Metadata(PathBuf, Option<PathBuf>),
}

fn classify(entry: &Path) -> Option<Found> {
    // DirEntry::metadata does not traverse links; symlinked dist-info directories are a normal
    // layout (Nix, Debian, symlink installs), so stat the target.
    let name = entry.file_name()?.to_string_lossy();
    if !name.ends_with(".dist-info") && !name.ends_with(".egg-info") && !name.ends_with(".egg-link")
    {
        return None;
    }
    let kind = fs::metadata(entry).ok()?.file_type();
    if kind.is_file() && name.ends_with(".egg-link") {
        // Its first line reaches the freeze output: through a link, that of any readable file.
        return (!entry.is_symlink()).then_some(Found::EggLink);
    }
    let (metadata_file, package_metadata_dir) = if kind.is_dir() && name.ends_with(".dist-info") {
        (entry.join("METADATA"), Some(entry.to_path_buf()))
    } else if kind.is_dir() && name.ends_with(".egg-info") {
        (entry.join("PKG-INFO"), Some(entry.to_path_buf()))
    } else if kind.is_file() && name.ends_with(".egg-info") {
        // A single-file record has no directory of its own; the one holding it is shared by every
        // package there.
        (entry.to_path_buf(), None)
    } else {
        return None;
    };
    Some(Found::Metadata(metadata_file, package_metadata_dir))
}

#[cfg(unix)]
fn metadata_identity(path: &Path) -> io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt as _;

    let metadata = fs::metadata(path)?;
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
fn metadata_identity(path: &Path) -> io::Result<PathBuf> {
    path.canonicalize()
}

fn path_warnings(
    archive_paths: &BTreeSet<PathBuf>,
    invalid_paths: &BTreeSet<PathBuf>,
    duplicates: BTreeMap<PathBuf, Vec<(String, String, String, PathBuf)>>,
) -> Vec<DiscoveryWarning> {
    let mut warnings = Vec::new();
    if !archive_paths.is_empty() {
        warnings.push(DiscoveryWarning {
            message: format!(
                "Warning: unsupported archives on the search path; the packages inside are not listed:\n{}\n{}\n",
                archive_paths
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join("\n"),
                "-".repeat(72)
            ),
            failure: true,
        });
    }
    if !invalid_paths.is_empty() {
        warnings.push(DiscoveryWarning {
            message: format!(
                "Warning: missing or invalid metadata in these site directories:\n{}\n{}\n",
                invalid_paths
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join("\n"),
                "-".repeat(72)
            ),
            failure: true,
        });
    }
    if !duplicates.is_empty() {
        let mut warning = String::from("Warning: duplicate package metadata:\n");
        for (path, packages) in duplicates {
            writeln!(warning, "\"{}\"", path.display()).expect("writing to a string cannot fail");
            for (name, version, first_version, first_path) in packages {
                writeln!(
                    warning,
                    "  {name:<32} {version:<16} (using {first_version}, \"{}\")",
                    first_path.display()
                )
                .expect("writing to a string cannot fail");
            }
        }
        warning.push_str("NOTE: This warning isn't a failure warning.\n");
        warning.push_str(&"-".repeat(72));
        warning.push('\n');
        warnings.push(DiscoveryWarning {
            message: warning,
            failure: false,
        });
    }
    warnings
}

pub fn read_input(path: &Path) -> io::Result<String> {
    read_limited(open_input(path)?)
}

fn open_input(path: &Path) -> io::Result<io::Take<fs::File>> {
    let size = regular_size(&fs::metadata(path)?)?;
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;

        // A pipe swapped in after the metadata lookup must not block the open.
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    let size = size.min(regular_size(&file.metadata()?)?);
    Ok(io::Read::take(file, size.saturating_add(1)))
}

fn regular_size(metadata: &fs::Metadata) -> io::Result<u64> {
    metadata
        .is_file()
        .then_some(metadata.len())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"))
}

fn read_bounded(path: &Path) -> io::Result<String> {
    read_limited(open_bounded(path)?)
}

fn read_limited(mut reader: io::Take<fs::File>) -> io::Result<String> {
    let mut content = String::new();
    io::Read::read_to_string(&mut reader, &mut content)?;
    if reader.limit() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            "file too large",
        ));
    }
    Ok(content)
}

// Older PKG-INFO files fold the whole description into a header.
fn open_bounded(path: &Path) -> io::Result<io::Take<fs::File>> {
    const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
    regular_size(&fs::metadata(path)?)?;
    Ok(io::Read::take(fs::File::open(path)?, MAX_FILE_BYTES + 1))
}

fn read_headers(path: &Path) -> Result<String, Error> {
    // METADATA bodies embed whole package descriptions; the headers end at the first blank
    // line, so stop reading there instead of loading the full file.
    let mut reader = io::BufReader::new(open_bounded(path)?);
    let mut headers = String::new();
    loop {
        let start = headers.len();
        if io::BufRead::read_line(&mut reader, &mut headers)? == 0
            || matches!(&headers[start..], "\n" | "\r\n")
        {
            if reader.get_ref().limit() == 0 {
                return Err(io::Error::new(io::ErrorKind::FileTooLarge, "headers too long").into());
            }
            headers.truncate(start);
            return Ok(headers);
        }
        if headers.ends_with("\r\n") {
            headers.truncate(headers.len() - 2);
            headers.push('\n');
        }
    }
}

// Warnings and reverse renderers copy a package's name and version once per requirement or edge,
// so an unbounded one makes the output grow with the product of its length and the edge count.
const fn oversized_identity(name: &str, version: &str) -> Option<&'static str> {
    if name.len() > MAX_IDENTITY_LENGTH {
        Some("name")
    } else if version.len() > MAX_IDENTITY_LENGTH {
        Some("version")
    } else {
        None
    }
}

// A marker over either limit is rejected before parsing. `Marker` evaluates one in time and
// memory proportional to its length, so the limits only bound what a single requirement costs.
pub const MAX_MARKER_LENGTH: usize = 1024;
pub const MAX_MARKER_EXTRAS: usize = 16;

pub fn oversized_marker(marker: &str) -> bool {
    marker.len() > MAX_MARKER_LENGTH
        || marker
            .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .filter(|word| *word == "extra")
            .count()
            > MAX_MARKER_EXTRAS
}

// pep508_rs copies the whole requirement once for each extra and, at each whitespace character of
// a URL, reads to the end of the run to see whether the URL ends there, so the time to parse the
// text in front of the marker grows with the square of its length and of a whitespace run. A
// signed archive URL runs to about two kilobytes, and a path with spaces holds them one at a time.
pub const MAX_REQUIREMENT_LENGTH: usize = 4096;
pub const MAX_WHITESPACE_RUN: usize = 32;

pub fn oversized_requirement(raw: &str) -> bool {
    let (text, _) = split_requirement(raw);
    // The URL follows the first `@`, and a `;` with no whitespace after it belongs to the URL, so
    // a run counts wherever it comes after the `@`.
    let url = raw.split_once('@').map_or("", |(_, url)| url);
    text.len() > MAX_REQUIREMENT_LENGTH
        || url
            .split(|character: char| !character.is_whitespace())
            .any(|run| run.chars().count() > MAX_WHITESPACE_RUN)
}

// pep508_rs 0.9.2 diagnoses a trailing name separator only at end of input (konstin/pep508_rs#24).
pub fn parse_specifier<T: Pep508Url>(specifier: &str) -> Result<Requirement<T>, Pep508Error<T>> {
    let name = specifier.trim_start().split_once(|character: char| {
        !(character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_'))
    });
    let input = name
        .filter(|(name, _)| {
            name.starts_with(|character: char| character.is_ascii_alphanumeric())
                && name.ends_with(['.', '-', '_'])
        })
        .map_or(specifier, |(name, _)| name);
    Requirement::from_str(input)
}

// Package strings reach terminals, which act on ESC, BEL, CR and C1 sequences, and `dot`, which
// stops reading a line at NUL. U+FFFD keeps the tampering visible where dropping the character
// would hide it.
pub fn printable(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() && character != '\t' {
                char::REPLACEMENT_CHARACTER
            } else {
                character
            }
        })
        .collect()
}

// Multi-line text, such as a resolver message, keeps its line breaks.
pub fn printable_lines(value: &str) -> String {
    value
        .split('\n')
        .map(printable)
        .collect::<Vec<_>>()
        .join("\n")
}

// Freeze output is a pip requirements file, read line by line: a line break starts a new line, a
// leading '-' an option and '#' a comment, and a "coding:" in a comment on the first two lines
// makes pip decode the whole file with that codec (PEP 263). Valid project names and versions use
// none of these characters, so '?' replaces anything outside their alphabet and a leading
// non-alphanumeric.
fn requirement_text(value: &str) -> String {
    value
        .char_indices()
        .map(|(index, character)| {
            if character.is_ascii_alphanumeric()
                || (index > 0 && matches!(character, '.' | '_' | '-' | '!' | '+'))
            {
                character
            } else {
                '?'
            }
        })
        .collect()
}

// A pin ends its line, so a version that ends in an archive suffix would make the line a file name
// for pip; Windows also drops trailing dots from a path. A '-' in place of the suffix's '.' ends the
// line in no suffix pip knows, and PEP 440 reads both separators alike in a local version, the one
// part of a valid version that can spell a suffix, so the pin still names the same release.
fn pinned_version(value: &str) -> String {
    let mut version = requirement_text(value);
    let stem = version.trim_end_matches('.').to_ascii_lowercase();
    if PIP_ARCHIVE_SUFFIXES
        .iter()
        .any(|suffix| stem.ends_with(suffix))
        && let Some(dot) = stem.rfind('.')
    {
        version.replace_range(dot..=dot, "-");
    }
    version
}

// pip splits a requirements file with str.splitlines, which also breaks lines at U+001C to U+001E,
// U+0085, U+2028 and U+2029, and splits a line at spaces into the requirement and its options. A
// valid URL holds no raw whitespace or control characters, so percent-encoding them keeps the URL
// in one argument of one line and keeps escape sequences away from the terminal.
fn requirement_url(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    for character in value.chars() {
        if character.is_control() || character.is_whitespace() {
            for byte in character.encode_utf8(&mut [0; 4]).bytes() {
                write!(result, "%{byte:02X}").expect("writing to a string cannot fail");
            }
        } else {
            result.push(character);
        }
    }
    // pip joins a requirement ending in a backslash to the following line.
    if result.ends_with('\\') {
        result.pop();
        result.push_str("%5C");
    }
    result
}

// PEP 503: collapse each separator run to '-' and lowercase, keeping boundary separators.
pub fn canonicalize_name(name: &str) -> String {
    let mut result = String::with_capacity(name.len());
    let mut separator = false;
    for character in name.chars().flat_map(char::to_lowercase) {
        if matches!(character, '-' | '_' | '.') {
            separator = true;
        } else {
            if separator {
                result.push('-');
                separator = false;
            }
            result.push(character);
        }
    }
    if separator {
        result.push('-');
    }
    result
}
