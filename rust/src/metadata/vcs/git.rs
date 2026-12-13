use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tempfile::TempDir;

use crate::metadata::read_bounded;
use crate::process::ProcessRunner;

use super::shared::{
    CommandError, ExitStatusPolicy, VcsError, VcsRequirement, VcsResult, build_requirement,
    command, local_path, path_url,
};

pub(super) struct Git;

// Every editable in a monorepo shares the repository's remote and HEAD; resolve them once per
// root. The cache is thread-local and cleared per run, so a long-lived host process (a notebook
// kernel calling the engine repeatedly) never serves a stale commit.
type RootInfo = Result<(Rc<str>, String), VcsError>;
type ConfigRemote = Result<Rc<str>, VcsError>;

thread_local! {
    static ROOT_INFO: RefCell<HashMap<PathBuf, RootInfo>> = RefCell::new(HashMap::new());
    static CONFIG_REMOTES: RefCell<HashMap<PathBuf, ConfigRemote>> = RefCell::new(HashMap::new());
}

// The checkout comes from package metadata, and git applies its config before answering any
// command run inside it: `[include]` and `includeIf` read other files and `core.worktree` resolves
// another directory, so the output would reveal which paths exist outside the checkout. The root,
// HEAD and refs are therefore read as data, and git only parses the config file without includes.
impl super::Vcs for Git {
    fn marker(&self) -> &'static str {
        ".git"
    }

    fn accepts_marker(&self, path: &Path) -> bool {
        is_git_marker(path)
    }

    fn requirement(
        &self,
        processes: &dyn ProcessRunner,
        location: &Path,
        package: &str,
        root: &Path,
    ) -> VcsResult {
        let info = ROOT_INFO.with_borrow_mut(|cache| {
            cache
                .entry(root.to_path_buf())
                .or_insert_with(|| root_info(processes, root))
                .clone()
        });
        let (remote, commit) = match info {
            Ok(info) => info,
            Err(error) => return VcsResult::error("git", error),
        };
        // A relative remote uses the worktree root even when its config is shared.
        let Some(remote) = normalize_remote(&remote, root, location) else {
            return VcsResult::error("git", VcsError::InvalidRemote);
        };
        // pip decodes file URLs once before splitting the revision, then Git decodes the path.
        let remote = if remote
            .split_once("://")
            .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("file"))
        {
            Cow::Owned(remote.replace('%', "%25"))
        } else {
            remote
        };
        build_requirement(VcsRequirement {
            vcs: "git",
            remote: &remote,
            commit: &commit,
            package,
            location,
            root,
            always_prefix: true,
            include_subdirectory: true,
        })
    }

    fn reset_cache(&self) {
        ROOT_INFO.with_borrow_mut(HashMap::clear);
        CONFIG_REMOTES.with_borrow_mut(HashMap::clear);
    }
}

// Like git, skip a `.git` that is neither a directory nor a `gitdir:` file. Following a link here
// would make the root depend on whether the path it names exists.
fn is_git_marker(marker: &Path) -> bool {
    fs::symlink_metadata(marker).is_ok_and(|metadata| {
        metadata.is_dir()
            || (metadata.is_file()
                && marker
                    .parent()
                    .and_then(|root| data_file(root, ".git"))
                    .is_some_and(|content| content.starts_with("gitdir:")))
    })
}

fn root_info(processes: &dyn ProcessRunner, root: &Path) -> RootInfo {
    let git_dir = git_dir(root).ok_or(VcsError::NoRemote)?;
    let common_dir = common_dir(&git_dir);
    let config = common_dir.join("config");
    let file = config
        .to_str()
        .filter(|_| config.is_file())
        .ok_or(VcsError::NoRemote)?;
    let key = dunce::canonicalize(&config).map_err(|_| VcsError::NoRemote)?;
    let remote = CONFIG_REMOTES.with_borrow_mut(|cache| {
        cache
            .entry(key)
            .or_insert_with(|| {
                remote(processes, file)?
                    .map(Rc::from)
                    .ok_or(VcsError::NoRemote)
            })
            .clone()
    })?;
    let commit = if git_dir == common_dir
        && let Some(tables) = data_file(&git_dir, "reftable/tables.list")
    {
        reftable_head(processes, &git_dir, &tables)?
    } else {
        head_commit(&git_dir, &common_dir).ok_or(VcsError::NoRemote)?
    };
    Ok((remote, commit))
}

// A linked worktree or submodule has a `.git` file naming its git directory.
fn git_dir(root: &Path) -> Option<PathBuf> {
    let marker = root.join(".git");
    if fs::symlink_metadata(&marker).is_ok_and(|metadata| metadata.is_dir()) {
        return Some(marker);
    }
    let target = data_file(root, ".git")?;
    let git_dir = root.join(target.strip_prefix("gitdir:")?.trim());
    git_dir.is_dir().then_some(git_dir)
}

// A linked worktree keeps its branches, packed refs and config in the main git directory.
fn common_dir(git_dir: &Path) -> PathBuf {
    data_file(git_dir, "commondir").map_or_else(
        || git_dir.to_path_buf(),
        |common| git_dir.join(common.trim()),
    )
}

fn remote(processes: &dyn ProcessRunner, file: &str) -> Result<Option<String>, CommandError> {
    // Started inside the checkout, git would load the repository's config to set itself up.
    let output = command(
        processes,
        "git",
        &[
            "config",
            "--file",
            file,
            "--no-includes",
            "--get-regexp",
            r"remote\..*\.url",
        ],
        &outside_any_checkout(),
        ExitStatusPolicy::Ignore,
    )?;
    let lines = output.lines().collect::<Vec<_>>();
    let selected = lines
        .iter()
        .find(|line| line.starts_with("remote.origin.url "))
        .or_else(|| lines.first());
    Ok(selected
        .and_then(|line| line.split_once(' '))
        .map(|(_, value)| value.trim().to_string())
        .filter(|value| !value.is_empty()))
}

// Any account can create /tmp/.git, so on Unix git starts in the root, which only root can write.
// Windows gives each user a private temporary directory.
#[cfg(unix)]
fn outside_any_checkout() -> PathBuf {
    PathBuf::from("/")
}

#[cfg(not(unix))]
fn outside_any_checkout() -> PathBuf {
    std::env::temp_dir()
}

fn head_commit(git_dir: &Path, common_dir: &Path) -> Option<String> {
    let head = data_file(git_dir, "HEAD")?;
    let Some(reference) = head.strip_prefix("ref:").map(str::trim) else {
        return object_id(&head);
    };
    // A name that leaves refs/ would make the commit the first line of any file.
    let valid = reference.starts_with("refs/")
        && reference
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains('\\'));
    if !valid {
        return None;
    }
    [git_dir, common_dir]
        .iter()
        .find_map(|directory| data_file(directory, reference))
        .map_or_else(
            || packed_ref(common_dir, reference),
            |value| object_id(&value),
        )
}

// A reftable repository keeps its refs in binary tables, which git reads only after loading the
// repository's config. git therefore reads copies of the tables in a git directory whose config
// pipdeptree writes. A linked worktree splits its refs across two stores and freezes without a
// commit.
fn reftable_head(
    processes: &dyn ProcessRunner,
    git_dir: &Path,
    tables: &str,
) -> Result<String, VcsError> {
    let copy = || -> io::Result<TempDir> {
        let sandbox = tempfile::tempdir()?;
        let store = sandbox.path().join("reftable");
        fs::create_dir(&store)?;
        fs::create_dir(sandbox.path().join("objects"))?;
        fs::create_dir(sandbox.path().join("refs"))?;
        let source = fs::canonicalize(git_dir.join("reftable"))?;
        let mut budget = MAX_TABLE_BYTES;
        for name in tables.lines() {
            let table = fs::canonicalize(source.join(name))?;
            let size = fs::metadata(&table)?.len();
            if table.parent() != Some(&*source) || !table.is_file() || size > budget {
                return Err(io::ErrorKind::InvalidData.into());
            }
            budget -= size;
            fs::copy(&table, store.join(name))?;
        }
        fs::write(store.join("tables.list"), tables)?;
        fs::write(sandbox.path().join("HEAD"), "ref: refs/heads/.invalid\n")?;
        fs::write(
            sandbox.path().join("config"),
            "[core]\n\trepositoryformatversion = 1\n[extensions]\n\trefStorage = reftable\n",
        )?;
        Ok(sandbox)
    };
    let sandbox = copy().map_err(|_| VcsError::NoRemote)?;
    let directory = sandbox.path().to_str().ok_or(VcsError::NoRemote)?;
    let commit = command(
        processes,
        "git",
        &["--git-dir", directory, "rev-parse", "HEAD"],
        &outside_any_checkout(),
        ExitStatusPolicy::RequireSuccess,
    )?;
    object_id(&commit).ok_or(VcsError::NoRemote)
}

// Tables are copied whole, so a large one would only cost time and disk.
const MAX_TABLE_BYTES: u64 = 1 << 26;

fn packed_ref(common_dir: &Path, reference: &str) -> Option<String> {
    data_file(common_dir, "packed-refs")?
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(_, name)| *name == reference)
        .and_then(|(id, _)| object_id(id))
}

fn object_id(value: &str) -> Option<String> {
    let value = value.trim();
    (matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| value.to_ascii_lowercase())
}

// git follows a link from HEAD or a ref to another file in the git directory, as
// `core.preferSymlinkRefs` writes them, but one leading out of it would make the commit the first
// line of any file.
fn data_file(directory: &Path, name: &str) -> Option<String> {
    let path = fs::canonicalize(directory.join(name)).ok()?;
    (path.starts_with(fs::canonicalize(directory).ok()?) && path.is_file())
        .then(|| read_bounded(&path).ok())
        .flatten()
}

// The inspected repository's config chooses the remote, so classify it by syntax alone: probing the
// path would let the output reveal which files exist outside the repository and where links lead.
fn normalize_remote<'value>(
    value: &'value str,
    root: &Path,
    location: &Path,
) -> Option<Cow<'value, str>> {
    if let Some((scheme, _)) = value.split_once("://") {
        // Git passes the decoded path to the remote command for these transports.
        if ["ssh", "git", "file", "git+ssh", "ssh+git"]
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
        {
            return Some(Cow::Owned(quote_git_path(value)));
        }
        return Some(Cow::Borrowed(value));
    }
    if local_path(value)
        && let Some(url) = path_url(Path::new(value))
    {
        return Some(Cow::Owned(url));
    }
    // Like git, read a colon ahead of the first slash as host:path rather than a relative path.
    match value.split_once(':') {
        Some((host, _)) if !host.contains('/') => scp_remote(value),
        _ => {
            // The canonical root can disclose where a link in the recorded path points.
            let project = dunce::canonicalize(location).ok()?;
            let depth = project.strip_prefix(root).ok()?.components().count();
            let recorded = location.ancestors().nth(depth)?;
            (dunce::canonicalize(recorded).ok()? == root)
                .then(|| path_url(&recorded.join(value)))?
        }
    }
    .map(Cow::Owned)
}

fn scp_remote(value: &str) -> Option<String> {
    let (host, path) = value.split_once(':')?;
    if host.contains(['/', ':'])
        || path.is_empty()
        || !path.as_bytes()[0].is_ascii_alphanumeric()
        || path.contains(':')
    {
        return None;
    }
    let valid_host = host.split_once('@').map_or_else(
        || !host.is_empty(),
        |(user, hostname)| {
            !user.is_empty()
                && user
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_')
                && !hostname.is_empty()
        },
    );
    valid_host.then(|| format!("ssh://{host}/{}", quote_git_path(&path.replace('%', "%25"))))
}

fn quote_git_path(path: &str) -> String {
    path.replace('?', "%3F").replace('#', "%23")
}
