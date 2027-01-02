use std::collections::{HashMap, HashSet};
use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use pep508_rs::{PackageName, Requirement, VerbatimUrl, VersionOrUrl, expand_env_vars};
use percent_encoding::percent_decode_str;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyAnyMethods, PyModule};
use pyo3::pybacked::PyBackedStr;
use pyo3::types::{
    IntoPyDict, PyDict, PyDictMethods, PyList, PyListMethods, PyStringMethods, PyTuple,
};
use pyo3::{PyResult, Python};
use serde::{Deserialize, Serialize};
use tempfile::TempDir;
use url::Url;

use crate::Error;
use crate::marker::{Marker, split_requirement};
use crate::metadata::{
    Discovered, DiscoveryWarning, MAX_REQUIREMENT_LENGTH, MAX_WHITESPACE_RUN, Package,
    ResolvedDeclaration, ResolvedEdge, oversized_requirement, parse_specifier, printable,
    read_input,
};

const RESOLVER_IMPORT_ERROR: &str =
    "The from-index subcommand requires nab, nab-index and nab-project";
const PYPI_NAME: &str = "pypi";
const PYPI_URL: &str = "https://pypi.org/simple";
const SOURCE_CONSTRAINT_ERROR: &str = "source requirements cannot be constraints";

#[derive(Debug, Default)]
struct Inputs {
    requirements: Vec<String>,
    constraints: Vec<String>,
    local_sources: Vec<LocalSource>,
    local_source_indices: HashMap<PathBuf, usize>,
    vcs_sources: Vec<VcsSource>,
    indexes: Option<Vec<Index>>,
    resolved_files: HashMap<OsString, RequirementsFile>,
    parsed_files: HashSet<(RequirementsFile, bool)>,
    warnings: Vec<DiscoveryWarning>,
    skipped_index_warnings: usize,
}

// A file's resolved path and the resolved directory it was reached through: a link to the file
// from another directory gives its relative paths another base, so it is another file to read.
type RequirementsFile = (PathBuf, PathBuf);

#[derive(Clone, Debug, Serialize)]
struct Index {
    name: String,
    url: String,
}

#[derive(Clone, Debug, Serialize)]
struct LocalSource {
    name: String,
    path: String,
    editable: bool,
}

#[derive(Clone, Debug, Serialize)]
struct VcsSource {
    name: String,
    url: String,
    #[serde(skip)]
    dependency: String,
}

#[derive(Clone, Copy)]
struct Location<'a> {
    file: &'a Path,
    line: usize,
}

impl<'a> Location<'a> {
    fn directory(self) -> &'a Path {
        self.file.parent().unwrap_or(self.file)
    }
}

impl fmt::Display for Location<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", printable_path(self.file), self.line)
    }
}

fn printable_path(path: &Path) -> String {
    printable(&path.to_string_lossy())
}

struct ResolverModules<'py> {
    multi_index: pyo3::Bound<'py, PyModule>,
    transport: pyo3::Bound<'py, PyModule>,
    config: pyo3::Bound<'py, PyModule>,
    resolve: pyo3::Bound<'py, PyModule>,
}

#[derive(Debug, Deserialize)]
struct PyProject {
    project: Option<ProjectInput>,
}

#[derive(Debug, Deserialize)]
struct ProjectInput {
    name: Option<String>,
    #[serde(default)]
    dependencies: Vec<String>,
}

#[derive(Debug, Serialize)]
struct GeneratedPyProject {
    project: GeneratedProject,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<Tool>,
}

#[derive(Debug, Serialize)]
struct GeneratedProject {
    name: &'static str,
    version: &'static str,
    dependencies: Vec<String>,
}

#[derive(Debug, Serialize)]
struct Tool {
    nab: Nab,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
struct Nab {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    constraints: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    local_sources: Vec<LocalSource>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    vcs_sources: Vec<VcsSource>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    package_rules: Vec<PackageRule>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    indexes: Vec<Index>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
struct PackageRule {
    r#match: [String; 1],
    build_policy: &'static str,
}

pub fn resolve(
    py: Python<'_>,
    requirements: &[String],
    requirement_files: &[PathBuf],
    pyproject_files: &[PathBuf],
    index_url: Option<&str>,
    extra_index_urls: &[String],
    warnings: &mut Vec<DiscoveryWarning>,
) -> Result<Discovered, Error> {
    // Nab logs what it skips while reading the index, such as a release whose metadata does not
    // parse, quoting that metadata. Without a handler, Python's last-resort handler writes the
    // record to stderr unescaped and regardless of --warn.
    let queue_class = PyModule::import(py, "queue")?.getattr("SimpleQueue")?;
    let queue = queue_class.call0()?;
    let handler = PyModule::import(py, "logging.handlers")?
        .getattr("QueueHandler")?
        .call1((&queue,))?;
    handler.call_method1("setLevel", ("WARNING",))?;
    let logging = PyModule::import(py, "logging")?;
    // The top-level loggers Nab's modules log under, as listed in nab.output._NAB_LOGGERS.
    let names = [
        "nab",
        "nab_markersets",
        "nab_provider",
        "nab_project",
        "nab_index",
        "nab_resolver",
    ];
    let get_logger = |name| logging.call_method1("getLogger", (name,));
    let loggers = names
        .into_iter()
        .map(get_logger)
        .collect::<PyResult<Vec<_>>>()?;
    for logger in &loggers {
        logger.call_method1("addHandler", (&handler,))?;
    }
    let resolved = resolve_requirements(
        py,
        requirements,
        requirement_files,
        pyproject_files,
        index_url,
        extra_index_urls,
        warnings,
    );
    for logger in &loggers {
        logger.call_method1("removeHandler", (&handler,))?;
    }
    let mut messages = Vec::new();
    while !queue.call_method0("empty")?.extract::<bool>()? {
        let record = queue.call_method0("get_nowait")?;
        let message = record.call_method0("getMessage")?.extract::<String>()?;
        messages.extend(
            message
                .split('\n')
                .map(|line| format!("  | {}", printable(line))),
        );
    }
    if !messages.is_empty() {
        warnings.push(DiscoveryWarning {
            message: format!(
                "Warning: the resolver reported:\n{}\n{}\n",
                messages.join("\n"),
                "-".repeat(72)
            ),
            failure: false,
        });
    }
    resolved
}

fn resolve_requirements(
    py: Python<'_>,
    requirements: &[String],
    requirement_files: &[PathBuf],
    pyproject_files: &[PathBuf],
    index_url: Option<&str>,
    extra_index_urls: &[String],
    warnings: &mut Vec<DiscoveryWarning>,
) -> Result<Discovered, Error> {
    let indexes = resolve_indexes(index_url, extra_index_urls);
    let result =
        if requirements.is_empty() && requirement_files.is_empty() && pyproject_files.len() == 1 {
            let path = require_file(&pyproject_files[0])?;
            resolve_pyproject(py, path, indexes.as_deref(), Some(&read_input(path)?))?
        } else {
            let mut inputs = Inputs {
                indexes,
                ..Inputs::default()
            };
            for path in pyproject_files {
                inputs.requirements.extend(
                    read_pyproject(require_file(path)?)?
                        .project
                        .map_or_default(|project| project.dependencies),
                );
            }
            for path in requirement_files {
                parse_requirements_file(require_file(path)?, false, &mut inputs, &mut Vec::new())?;
            }
            for requirement in requirements {
                parse_requirement(requirement, None, false, &mut inputs)?;
            }
            append_index_warnings(&mut inputs, warnings);
            let directory = private_tempdir()?;
            let path = directory.path().join("pyproject.toml");
            fs::write(&path, render_pyproject(&inputs))?;
            // The generated project belongs to no workspace. A workspace declared beside it
            // could replace packages from the index, so disable workspace discovery.
            resolve_pyproject(py, &path, None, None)?
        };
    adapt_result(&result)
}

fn append_index_warnings(inputs: &mut Inputs, warnings: &mut Vec<DiscoveryWarning>) {
    warnings.append(&mut inputs.warnings);
    if inputs.skipped_index_warnings != 0 {
        warnings.push(DiscoveryWarning {
            message: format!(
                "Warning: from-index ignored more index option lines in requirements files ({})\n",
                inputs.skipped_index_warnings
            ),
            failure: true,
        });
    }
}

// The generated project includes requirements and index URLs from private files and variables.
// Keep it inaccessible to other accounts even when the caller has a permissive umask.
#[cfg(unix)]
fn private_tempdir() -> std::io::Result<TempDir> {
    use std::os::unix::fs::PermissionsExt as _;

    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
}

#[cfg(not(unix))]
fn private_tempdir() -> std::io::Result<TempDir> {
    tempfile::tempdir()
}

fn resolve_indexes(index_url: Option<&str>, extra_index_urls: &[String]) -> Option<Vec<Index>> {
    // An empty variable counts as unset, so `PIP_INDEX_URL=` keeps the PyPI default like pip's
    // or-chain, and `PIP_EXTRA_INDEX_URL=` leaves `UV_EXTRA_INDEX_URL` in effect.
    let variable = |name| env::var(name).ok().filter(|value| !value.is_empty());
    let primary = index_url
        .map(ToOwned::to_owned)
        .filter(|value| !value.is_empty())
        .or_else(|| variable("PIP_INDEX_URL"))
        .or_else(|| variable("UV_INDEX_URL"));
    let extras = if extra_index_urls.is_empty() {
        variable("PIP_EXTRA_INDEX_URL")
            .or_else(|| variable("UV_EXTRA_INDEX_URL"))
            .map_or_default(|value| value.split_whitespace().map(ToOwned::to_owned).collect())
    } else {
        extra_index_urls.to_vec()
    };
    if primary.is_none() && extras.is_empty() {
        return None;
    }
    let mut indexes = vec![primary.map(without_credentials).map_or_else(
        || Index {
            name: PYPI_NAME.to_string(),
            url: PYPI_URL.to_string(),
        },
        |url| Index {
            name: if url == PYPI_URL {
                PYPI_NAME.to_string()
            } else {
                "primary".to_string()
            },
            url,
        },
    )];
    indexes.extend(extras.into_iter().enumerate().map(|(position, url)| Index {
        name: format!("extra-{}", position + 1),
        url: without_credentials(url),
    }));
    Some(indexes)
}

// Nab sends no credentials from an index URL, but quotes the URL in its error messages, so the
// user name and password would reach stderr without ever authenticating a request.
fn without_credentials(url: String) -> String {
    match Url::parse(&url) {
        Ok(mut parsed) if !parsed.username().is_empty() || parsed.password().is_some() => {
            parsed
                .set_username("")
                .and_then(|()| parsed.set_password(None))
                .expect("a URL with credentials has a host");
            parsed.into()
        }
        // The HTTP client also accepts IPv6 zone identifiers, which url rejects.
        Err(_) if let Some((scheme, rest)) = url.split_once("://") => {
            let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
            let host = authority.rsplit('@').next().unwrap();
            format!("{scheme}://{host}{tail}")
        }
        _ => url,
    }
}

fn parse_requirements_file(
    path: &Path,
    constraint: bool,
    inputs: &mut Inputs,
    stack: &mut Vec<RequirementsFile>,
) -> Result<(), Error> {
    // Each include recurses on the caller's thread, so a long chain of distinct files would
    // overflow its stack; hand-written layouts nest a few levels.
    const MAX_DEPTH: usize = 100;
    // Messages and relative paths in the file use the path as written, as pip does; only the
    // cycle and parse-once checks follow links.
    let path = std::path::absolute(path)?;
    let error = |error: std::io::Error| {
        Error::message(format!(
            "requirements file {}: {error}",
            printable_path(&path)
        ))
    };
    let mut location = Location {
        file: &path,
        line: 0,
    };
    let file = if let Some(file) = inputs.resolved_files.get(path.as_os_str()) {
        file.clone()
    } else {
        let file = (
            dunce::canonicalize(&path).map_err(error)?,
            dunce::canonicalize(location.directory())?,
        );
        inputs
            .resolved_files
            .insert(path.as_os_str().to_owned(), file.clone());
        file
    };
    if stack.contains(&file) {
        return Err(Error::message(format!(
            "recursive requirements include: {}",
            printable_path(&path)
        )));
    }
    // A repeated include adds the same entries, and a file reached along many include paths
    // would otherwise be parsed once per path.
    if !inputs.parsed_files.insert((file.clone(), constraint)) {
        return Ok(());
    }
    if stack.len() == MAX_DEPTH {
        return Err(Error::message(format!(
            "requirements include nested deeper than {MAX_DEPTH} levels: {}",
            printable_path(&path)
        )));
    }
    stack.push(file);
    let content = read_input(&path).map_err(error)?;
    let mut logical = String::new();
    for (index, raw_line) in content.lines().enumerate() {
        if logical.is_empty() {
            location.line = index + 1;
        }
        let line = raw_line.trim();
        // pip never continues a comment line.
        if line.ends_with('\\') && !line.starts_with('#') {
            logical.push_str(line.trim_end_matches('\\').trim_end());
            logical.push(' ');
            continue;
        }
        logical.push_str(line);
        let line = strip_comment(&logical).trim();
        (!line.is_empty())
            .then(|| parse_requirements_line(line, location, constraint, inputs, stack))
            .transpose()?;
        logical.clear();
    }
    if !logical.trim().is_empty() {
        parse_requirements_line(
            strip_comment(&logical).trim(),
            location,
            constraint,
            inputs,
            stack,
        )?;
    }
    stack.pop();
    Ok(())
}

fn parse_requirements_line(
    line: &str,
    location: Location<'_>,
    constraint: bool,
    inputs: &mut Inputs,
    stack: &mut Vec<RequirementsFile>,
) -> Result<(), Error> {
    let base = location.directory();
    // pip treats -r inside a constraints file as another constraints file.
    if let Some(value) = option_value(line, "-r", "--requirement") {
        return parse_requirements_file(&include_path(value, location)?, constraint, inputs, stack);
    }
    if let Some(value) = option_value(line, "-c", "--constraint") {
        return parse_requirements_file(&include_path(value, location)?, true, inputs, stack);
    }
    if let Some(value) = option_value(line, "-e", "--editable") {
        if constraint {
            return Err(Error::message(SOURCE_CONSTRAINT_ERROR));
        }
        // pip accepts editable VCS URLs; the resolver has no editable mode for them, so they
        // map to plain VCS sources like the Python engine did.
        if value.trim_start().starts_with("git+") {
            return translate_source(value, base, inputs);
        }
        return add_local_source(value, base, true, inputs);
    }
    if line.starts_with('-') {
        // pip applies an index option here to the whole install, while the resolve reads its
        // indexes from the command line and environment, so skipping one changes the index used.
        let (option, flag) = match line.split([' ', '\t', '=']).next() {
            Some(option @ ("--index-url" | "--extra-index-url")) => (option, option),
            Some(option) if option.starts_with("-i") => ("-i", "--index-url"),
            _ => return Ok(()),
        };
        if inputs.warnings.len() == 3 {
            inputs.skipped_index_warnings += 1;
            return Ok(());
        }
        inputs.warnings.push(DiscoveryWarning {
            message: format!(
                "Warning: {location}: from-index ignores {option} in requirements files; pass {flag} on \
                 the command line\n"
            ),
            failure: true,
        });
        return Ok(());
    }
    let requirement = line.split(" --hash=").next().unwrap_or(line).trim();
    parse_requirement(requirement, Some(location), constraint, inputs)
}

// pip downloads an include given as a URL. Such a URL can carry a token, so the error names the
// line instead of repeating it.
fn include_path(value: &str, location: Location<'_>) -> Result<PathBuf, Error> {
    if has_url_scheme(value) {
        return Err(Error::message(format!(
            "{location}: a requirements include must be a local path, not a URL"
        )));
    }
    Ok(lexical_absolute(&location.directory().join(value))?)
}

// pip's os.path.abspath folds ".." against the path as written, before any link is followed.
fn lexical_absolute(path: &Path) -> std::io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    // Windows passes a \\?\ path to the file system unparsed, so ".." in it names an entry.
    #[cfg(windows)]
    if matches!(
        path.components().next(),
        Some(Component::Prefix(prefix)) if prefix.kind().is_verbatim()
    ) {
        return Ok(path);
    }
    Ok(path
        .components()
        .fold(PathBuf::new(), |mut folded, component| {
            if component == Component::ParentDir {
                folded.pop();
            } else {
                folded.push(component);
            }
            folded
        }))
}

fn parse_requirement(
    raw: &str,
    location: Option<Location<'_>>,
    constraint: bool,
    inputs: &mut Inputs,
) -> Result<(), Error> {
    // The parser reads an extras list and a whitespace run in a URL in quadratic time, so a
    // requirement over either limit is rejected before parsing and located like an invalid one.
    if oversized_requirement(raw) {
        let place = location.map_or_default(|location| format!("{location}: "));
        return Err(Error::message(format!(
            "{place}requirement is longer than {MAX_REQUIREMENT_LENGTH} bytes before its marker \
             or has more than {MAX_WHITESPACE_RUN} whitespace characters in a row after its '@'"
        )));
    }
    // The parser's error repeats the whole input. An include can name a file that holds a
    // credential rather than requirements, so a line read from a file is reported by location.
    let invalid = |error: String| {
        Error::message(
            location.map_or(error, |location| format!("{location}: invalid requirement")),
        )
    };
    // pep508_rs would fold the marker into a decision diagram that its length does not bound, so
    // it parses the requirement without the marker, which reaches the resolver as written.
    let (specifier, marker) = split_requirement(raw);
    let parsed = parse_specifier::<VerbatimUrl>(specifier)
        .map_err(|error| error.to_string())
        .and_then(|requirement| match marker {
            Some(marker) if Marker::parse(marker, None).is_none() => {
                Err(format!("invalid marker: {}", printable(marker.trim())))
            }
            _ => Ok(requirement),
        });
    let requirement = match parsed {
        Ok(requirement) => requirement,
        Err(error) if looks_like_source(raw) && raw.contains(" @ ") => return Err(invalid(error)),
        Err(_) if looks_like_source(raw) => {
            if constraint {
                return Err(Error::message(SOURCE_CONSTRAINT_ERROR));
            }
            let base = location.map_or_else(|| Path::new("."), Location::directory);
            return translate_source(raw, base, inputs);
        }
        Err(error) => return Err(invalid(error)),
    };
    if constraint {
        if matches!(requirement.version_or_url, Some(VersionOrUrl::Url(_))) {
            return Err(Error::message(SOURCE_CONSTRAINT_ERROR));
        }
        if !requirement.extras.is_empty() {
            return Err(Error::message(format!(
                "the index resolver cannot constrain extras: {}",
                printable(raw)
            )));
        }
        inputs.constraints.push(with_marker(&requirement, marker));
        return Ok(());
    }
    if let Some(VersionOrUrl::Url(url)) = &requirement.version_or_url {
        return translate_url(&requirement, url, marker, inputs);
    }
    inputs.requirements.push(with_marker(&requirement, marker));
    Ok(())
}

fn with_marker(requirement: &Requirement<VerbatimUrl>, marker: Option<&str>) -> String {
    marker.map_or_else(
        || requirement.to_string(),
        |marker| format!("{requirement} ; {}", marker.trim()),
    )
}

fn translate_source(raw: &str, base: &Path, inputs: &mut Inputs) -> Result<(), Error> {
    let raw = raw.trim();
    if raw.starts_with("git+") {
        if let Some(name) = egg_fragment_name(raw) {
            validate_vcs_pin(raw)?;
            inputs.vcs_sources.push(VcsSource {
                name: name.to_string(),
                url: raw.to_string(),
                dependency: name.to_string(),
            });
            return Ok(());
        }
        return Err(Error::message(format!(
            "VCS requirement needs an explicit name (use 'name @ git+...' or '#egg=name'): {}",
            printable(&without_credentials(raw.to_string()))
        )));
    }
    add_local_source(raw, base, false, inputs)
}

fn egg_fragment_name(url: &str) -> Option<&str> {
    let (_, fragment) = url.split_once('#')?;
    fragment
        .split('&')
        .find_map(|parameter| parameter.strip_prefix("egg="))
        .filter(|name| !name.is_empty())
}

fn translate_url(
    requirement: &Requirement<VerbatimUrl>,
    url: &VerbatimUrl,
    marker: Option<&str>,
    inputs: &mut Inputs,
) -> Result<(), Error> {
    let value = url
        .given()
        .expect("requirements parsed from user input retain their URL")
        .to_owned();
    if value.starts_with("git+") {
        validate_vcs_pin(&value)?;
        // The resolver reads the dependency, so it carries the extras and marker the URL drops.
        let mut dependency = requirement.clone();
        dependency.clear_url();
        inputs.vcs_sources.push(VcsSource {
            name: requirement.name.to_string(),
            url: value,
            dependency: with_marker(&dependency, marker),
        });
        return Ok(());
    }
    if url.scheme() == "file" {
        return add_local_source_path(&file_url_path(&expand_env_vars(&value))?, false, inputs);
    }
    Err(Error::message(format!(
        "URL requirements are not supported by the index resolver: {} @ {}",
        requirement.name,
        printable(&without_credentials(value))
    )))
}

fn add_local_source(
    raw: &str,
    base: &Path,
    editable: bool,
    inputs: &mut Inputs,
) -> Result<(), Error> {
    let path = if raw.starts_with("file:") {
        file_url_path(raw)?
    } else if has_url_scheme(raw) {
        return Err(Error::message(format!(
            "URL requirements are not supported by the index resolver: {}",
            printable(&without_credentials(raw.to_string()))
        )));
    } else {
        let path = PathBuf::from(raw);
        if path.is_absolute() {
            path
        } else {
            base.join(path)
        }
    };
    add_local_source_path(&path, editable, inputs)
}

// pip's url_to_path keeps the path of a file: URL that has no authority as written, so
// file:pkg and file:./pkg stay relative and resolve against the working directory.
fn file_url_path(url: &str) -> Result<PathBuf, Error> {
    let invalid = || Error::message(format!("invalid local file URL: {}", printable(url)));
    match url.get("file:".len()..) {
        Some(path) if !path.starts_with("//") => {
            let path = path.find(['?', '#']).map_or(path, |end| &path[..end]);
            let path = percent_decode_str(path)
                .decode_utf8()
                .map_err(|_| invalid())?;
            Ok(PathBuf::from(strip_drive_slash(&path)))
        }
        _ => Url::parse(url)
            .ok()
            .and_then(|url| url.to_file_path().ok())
            .ok_or_else(invalid),
    }
}

// pip drops the slash urlsplit leaves before a drive letter, so file:/C:/pkg reads C:/pkg.
#[cfg(windows)]
fn strip_drive_slash(path: &str) -> &str {
    match path.as_bytes() {
        [b'/', drive, b':', rest @ ..]
            if drive.is_ascii_alphabetic() && matches!(rest, [] | [b'/', ..]) =>
        {
            &path[1..]
        }
        _ => path,
    }
}

#[cfg(not(windows))]
const fn strip_drive_slash(path: &str) -> &str {
    path
}

fn add_local_source_path(path: &Path, editable: bool, inputs: &mut Inputs) -> Result<(), Error> {
    // std's canonicalize gives a \\?\ path on Windows, where "." does not resolve, so the build
    // frontend rejects backend-path = ["."]; dunce returns the plain form when one exists.
    let error = |error: std::io::Error| {
        Error::message(format!(
            "editable/local source {}: {error}",
            printable_path(path)
        ))
    };
    let path = lexical_absolute(path).map_err(error)?;
    if let Some(&index) = inputs.local_source_indices.get(&path) {
        inputs.local_sources[index].editable |= editable;
        return Ok(());
    }
    let canonical = dunce::canonicalize(&path).map_err(error)?;
    if let Some(&index) = inputs.local_source_indices.get(&canonical) {
        inputs.local_source_indices.insert(path, index);
        inputs.local_sources[index].editable |= editable;
        return Ok(());
    }
    let pyproject = canonical.join("pyproject.toml");
    if !pyproject.is_file() {
        return Err(Error::message(format!(
            "editable/local source must be a directory with a pyproject.toml: {}",
            printable_path(&path)
        )));
    }
    let project = read_pyproject(&pyproject)?;
    let name = project
        .project
        .and_then(|project| project.name)
        .ok_or_else(|| {
            Error::message(format!(
                "cannot determine package name for editable/local source {}: \
                 its pyproject.toml has no [project].name",
                printable_path(&path)
            ))
        })?;
    let index = inputs.local_sources.len();
    inputs.local_sources.push(LocalSource {
        name,
        path: canonical.to_string_lossy().into_owned(),
        editable,
    });
    if path != canonical {
        inputs.local_source_indices.insert(path, index);
    }
    inputs.local_source_indices.insert(canonical, index);
    Ok(())
}

fn validate_vcs_pin(url: &str) -> Result<(), Error> {
    let reference = url
        .split('#')
        .next()
        .and_then(|value| value.rsplit_once('@'))
        .map(|(_, reference)| reference);
    if reference.is_none_or(|reference| {
        reference.len() != 40
            || !reference
                .chars()
                .all(|character| character.is_ascii_hexdigit())
    }) {
        return Err(Error::message(format!(
            "VCS requirement must be pinned to a full commit sha: {}",
            printable(&without_credentials(url.to_string()))
        )));
    }
    Ok(())
}

fn read_pyproject(path: &Path) -> Result<PyProject, Error> {
    let content = read_input(path)?;
    toml::from_str(&content).map_err(|error| Error::malformed_toml(&content, &error))
}

fn render_pyproject(inputs: &Inputs) -> String {
    let mut dependencies = inputs.requirements.clone();
    dependencies.extend(
        inputs
            .local_sources
            .iter()
            .map(|source| source.name.clone()),
    );
    dependencies.extend(
        inputs
            .vcs_sources
            .iter()
            .map(|source| source.dependency.clone()),
    );
    let has_sources = !inputs.local_sources.is_empty() || !inputs.vcs_sources.is_empty();
    let indexes = inputs.indexes.clone().unwrap_or_default();
    let has_nab = !inputs.constraints.is_empty() || has_sources || !indexes.is_empty();
    let project = GeneratedPyProject {
        project: GeneratedProject {
            name: "pipdeptree-from-index",
            version: "0",
            dependencies,
        },
        tool: has_nab.then(|| Tool {
            nab: Nab {
                constraints: inputs.constraints.clone(),
                local_sources: inputs.local_sources.clone(),
                // The resolver's default policy admits the exact URL of each listed source.
                vcs_sources: inputs.vcs_sources.clone(),
                // The resolver's default policy already builds a listed local source. A listed
                // clone needs build-remote, which, set for the whole resolve, would also run the
                // backend of every sdist fetched from the index, so only the named clones get it.
                package_rules: inputs
                    .vcs_sources
                    .iter()
                    .map(|source| PackageRule {
                        r#match: [source.name.clone()],
                        build_policy: "build-remote",
                    })
                    .collect(),
                indexes,
            },
        }),
    };
    toml::to_string(&project).expect("generated pyproject data is TOML serializable")
}

fn resolve_pyproject<'py>(
    py: Python<'py>,
    path: &Path,
    indexes: Option<&[Index]>,
    contents: Option<&str>,
) -> Result<pyo3::Bound<'py, pyo3::PyAny>, Error> {
    ResolverModules::import(py)?
        .resolve(py, path, indexes, contents)
        .map_err(Error::from)
}

impl<'py> ResolverModules<'py> {
    fn import(py: Python<'py>) -> Result<Self, Error> {
        let import = |name| {
            PyModule::import(py, name).map_err(|error| {
                if error.is_instance_of::<pyo3::exceptions::PyModuleNotFoundError>(py) {
                    Error::message(RESOLVER_IMPORT_ERROR)
                } else {
                    Error::message(error.to_string())
                }
            })
        };
        Ok(Self {
            multi_index: import("nab_index.multi_index")?,
            transport: import("nab_index.urllib3_async_transport")?,
            config: import("nab.config.model")?,
            resolve: import("nab_project.resolve")?,
        })
    }

    fn resolve(
        &self,
        py: Python<'py>,
        path: &Path,
        indexes: Option<&[Index]>,
        contents: Option<&str>,
    ) -> PyResult<pyo3::Bound<'py, pyo3::PyAny>> {
        let pathlib = PyModule::import(py, "pathlib")?;
        let py_path = pathlib
            .getattr("Path")?
            .call1((path.to_string_lossy().as_ref(),))?;
        let kwargs = [("discover_workspace", contents.is_some())].into_py_dict(py)?;
        if let Some(contents) = contents {
            let document = PyModule::import(py, "nab_project.toml_io")?
                .getattr("loads")?
                .call1((contents,))
                .map_err(|error| {
                    PyValueError::new_err(format!(
                        "{} is not valid TOML: {}",
                        path.display(),
                        error.value(py)
                    ))
                })?;
            kwargs.set_item("project_document", document)?;
        }
        let mut config = self
            .config
            .getattr("read_pyproject_config")?
            .call((&py_path,), Some(&kwargs))?;
        if let Some(indexes) = indexes {
            let index_config = self.multi_index.getattr("IndexConfig")?;
            let configs = PyList::empty(py);
            for index in indexes {
                configs.append(index_config.call1((&index.name, &index.url))?)?;
            }
            let tuple = PyTuple::new(py, configs.iter())?;
            let kwargs = PyDict::new(py);
            kwargs.set_item("indexes", tuple)?;
            config = config.call_method("replace", (), Some(&kwargs))?;
        }
        kwargs.del_item("discover_workspace")?;
        let targets = self.config.getattr("plan_targets")?.call1((&config,))?;
        kwargs.set_item("targets", targets)?;
        kwargs.set_item("inputs", config.call_method0("resolve_inputs")?)?;
        kwargs.set_item("include_dependency_requirements", true)?;
        let cache_dir = if let Some(path) = env::var_os("NAB_CACHE_DIR") {
            if path.is_empty() {
                return Err(PyValueError::new_err(
                    "NAB_CACHE_DIR must be a non-empty path",
                ));
            }
            pathlib
                .getattr("Path")?
                .call1((path.to_string_lossy().as_ref(),))?
        } else if let Some(path) = env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
        {
            pathlib
                .getattr("Path")?
                .call1((path.to_string_lossy().as_ref(),))?
                .call_method1("joinpath", ("nab",))?
        } else {
            pathlib
                .getattr("Path")?
                .call_method0("home")?
                .call_method1("joinpath", (".cache", "nab"))?
        };
        kwargs.set_item("cache_dir", cache_dir)?;
        let transport = self.transport.getattr("Urllib3AsyncTransport")?.call0()?;
        self.resolve
            .getattr("resolve_for_targets")?
            .call((&py_path, transport), Some(&kwargs))
    }
}

fn adapt_result(result: &pyo3::Bound<'_, pyo3::PyAny>) -> Result<Discovered, Error> {
    // A target that cannot be resolved is reported rather than raised, so ask for the failure.
    // What is left is one result per planned target, and the generated project plans just the one.
    result.call_method0("raise_for_failure")?;
    let target = result.getattr("target_results")?.get_item(0)?;
    let pins = target.getattr("pins")?;
    let mut versions = HashMap::new();
    for item in pins.call_method0("items")?.try_iter()? {
        let item = item?;
        let name: String = item.get_item(0)?.extract()?;
        let version = item.get_item(1)?.str()?.to_string_lossy().into_owned();
        versions.insert(name, version);
    }
    let lock = target.getattr("lock")?;
    let dependencies: HashMap<String, Vec<String>> = lock.getattr("dependencies")?.extract()?;
    let requirements = target.call_method0("dependency_requirements")?;
    let mut resolved_edges = HashMap::new();
    for (parent, children) in dependencies {
        let by_child = requirements.get_item(&parent)?;
        let mut edges = Vec::new();
        for child in children {
            // The graph parses each name as a requirement. The resolver accepts a name that ends
            // in an underscore, which PEP 508 does not, and `PackageName` accepts an empty one.
            if child.is_empty() || PackageName::from_str(&child).is_err() {
                return Err(Error::message(format!(
                    "package '{}' has a dependency whose name is not a project name",
                    printable(&parent)
                )));
            }
            let records = by_child.get_item(&child)?;
            let mut found = false;
            for record in records.try_iter()? {
                let record = record?;
                found = true;
                let text = |field: &str| -> PyResult<String> {
                    Ok(printable(&record.getattr(field)?.extract::<PyBackedStr>()?))
                };
                let extras = |field: &str| -> PyResult<Vec<String>> {
                    let values = record.getattr(field)?.try_iter()?;
                    values
                        .map(|extra| Ok(printable(&extra?.extract::<PyBackedStr>()?)))
                        .collect()
                };
                let condition: Option<PyBackedStr> =
                    record.getattr("requirement_condition")?.extract()?;
                let without_parent = record.getattr("required_without_parent_extras")?;
                edges.push(ResolvedEdge {
                    child: child.clone(),
                    declaration: Some(ResolvedDeclaration {
                        requirement_text: text("requirement_text")?,
                        dependency_specifier: text("dependency_specifier")?,
                        requirement_condition: condition.as_deref().map(printable),
                        dependency_extras: extras("dependency_extras")?,
                        required_for_parent_extras: extras("required_for_parent_extras")?,
                        required_without_parent_extras: without_parent.extract()?,
                    }),
                });
            }
            if !found {
                edges.push(ResolvedEdge {
                    child,
                    declaration: None,
                });
            }
        }
        resolved_edges.insert(parent, edges);
    }
    let packages = versions
        .iter()
        .map(|(name, version)| Package::synthetic(name, version, &[]))
        .collect::<Result<_, _>>()?;
    Ok(Discovered {
        packages,
        warnings: Vec::new(),
        resolved_edges: Some(resolved_edges),
    })
}

fn require_file(path: &Path) -> Result<&Path, Error> {
    if let Some(url) = path.to_str().filter(|text| has_url_scheme(text)) {
        return Err(Error::message(format!(
            "source file must be a local path, not a URL: {}",
            printable(&without_credentials(url.to_string()))
        )));
    }
    if path.is_file() {
        Ok(path)
    } else {
        Err(Error::message(format!(
            "source file does not exist: {}",
            printable_path(path)
        )))
    }
}

fn option_value<'a>(line: &'a str, short: &str, long: &str) -> Option<&'a str> {
    // pip's optparse also accepts an attached short value ("-rnested.txt").
    line.strip_prefix(&format!("{short} "))
        .or_else(|| line.strip_prefix(&format!("{long} ")))
        .or_else(|| line.strip_prefix(&format!("{long}=")))
        .or_else(|| {
            line.strip_prefix(short)
                .filter(|value| !value.is_empty() && !value.starts_with('-'))
        })
        .map(str::trim)
}

fn strip_comment(line: &str) -> &str {
    // pip strips a '#' preceded by any whitespace, not just a space.
    if line.starts_with('#') {
        return "";
    }
    line.char_indices()
        .find(|(position, character)| {
            *character == '#'
                && line[..*position]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace)
        })
        .map_or(line, |(position, _)| &line[..position])
}

fn looks_like_source(requirement: &str) -> bool {
    // A local source is spelled ./, ../, .\, ..\, an absolute path, a file: URL or a VCS URL,
    // matching what pip accepts; no filesystem probe is needed to recognize one. Any other URL
    // counts too, so it fails as an unsupported source instead of an invalid requirement.
    let requirement = requirement.trim();
    has_url_scheme(requirement)
        || Path::new(requirement).is_absolute()
        || ["./", "../", ".\\", "..\\", "/", "file:", "git+"]
            .iter()
            .any(|prefix| requirement.starts_with(prefix))
}

// A URL is not a path: joined to a directory it names a file spelled like the URL, which the
// author of that directory controls, so every caller that expects a path refuses it. A single
// letter before :// is a Windows drive (C://pkg), not a scheme.
fn has_url_scheme(value: &str) -> bool {
    value.split_once("://").is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|character: char| character.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character))
    })
}
