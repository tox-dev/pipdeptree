use std::fs;
use std::path::Path;

use crate::metadata::read_bounded;
use crate::process::ProcessRunner;

use super::shared::{
    ExitStatusPolicy, VcsError, VcsRequirement, VcsResult, build_requirement, command,
    normalize_local_remote,
};

pub(super) struct Hg;

impl super::Vcs for Hg {
    fn marker(&self) -> &'static str {
        ".hg"
    }

    fn accepts_file(&self, _path: &Path) -> bool {
        true
    }

    fn requirement(
        &self,
        processes: &dyn ProcessRunner,
        location: &Path,
        package: &str,
        root: &Path,
    ) -> VcsResult {
        if root.join(".hg/dirstate").is_symlink() {
            return VcsResult::error("hg", VcsError::NoRemote);
        }
        let commit = match required_command(processes, &["parents", "--template={node}"], root) {
            Ok(commit) => commit,
            Err(error) => return VcsResult::error("hg", error),
        };
        let Some(remote) = default_path(root).map(normalize_local_remote) else {
            return VcsResult::error("hg", VcsError::NoRemote);
        };
        build_requirement(VcsRequirement {
            vcs: "hg",
            remote: &remote,
            commit: &commit,
            package,
            location,
            root,
            always_prefix: false,
            include_subdirectory: true,
        })
    }
}

// hg runs with HGRCSKIPREPO (see `command`), so this reads the remote as data. It follows neither a
// linked .hg or hgrc nor `%include`, and the last assignment wins as in hg.
fn default_path(root: &Path) -> Option<String> {
    let store = root.join(".hg");
    let hgrc = store.join("hgrc");
    (fs::symlink_metadata(&store).ok()?.is_dir() && fs::symlink_metadata(&hgrc).ok()?.is_file())
        .then_some(())?;
    let content = read_bounded(&hgrc).ok()?;
    let mut in_paths = false;
    let mut remote = None;
    for line in content.lines() {
        if let Some((section, _)) = line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
            in_paths = section == "paths";
        } else if in_paths
            && let Some((name, value)) = line.split_once('=')
            && name.trim_end() == "default"
        {
            // An hg path can select a branch; the checkout commit already pins it.
            let path = value.split_once('#').map_or(value, |(path, _)| path);
            remote = Some(path.trim().to_string());
        }
    }
    // A list can begin with a local path and put credentials in a later URL.
    remote.filter(|remote| {
        !remote.is_empty()
            && !remote
                .split_once(',')
                .is_some_and(|(_, tail)| tail.contains("://"))
    })
}

fn required_command(
    processes: &dyn ProcessRunner,
    args: &[&str],
    root: &Path,
) -> Result<String, VcsError> {
    match command(
        processes,
        "hg",
        args,
        root,
        ExitStatusPolicy::RequireSuccess,
    ) {
        Ok(value) if !value.is_empty() => Ok(value),
        Ok(_) => Err(VcsError::NoRemote),
        Err(error) => Err(error.into()),
    }
}
