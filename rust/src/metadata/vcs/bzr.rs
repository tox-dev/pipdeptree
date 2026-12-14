use std::path::Path;

use crate::process::ProcessRunner;

use super::shared::{
    CommandError, ExitStatusPolicy, VcsError, VcsRequirement, VcsResult, build_requirement,
    command, normalize_local_remote,
};

pub(super) struct Bzr;

impl super::Vcs for Bzr {
    fn marker(&self) -> &'static str {
        ".bzr"
    }

    fn requirement(
        &self,
        processes: &dyn ProcessRunner,
        location: &Path,
        package: &str,
        root: &Path,
    ) -> VcsResult {
        // Even bzr info contacts the branch named by a lightweight checkout.
        let branch = root.join(".bzr/branch");
        let location_file = branch.join("location");
        if branch.is_symlink()
            || !location_file
                .symlink_metadata()
                .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        {
            return VcsResult::error("bzr", VcsError::NoRemote);
        }
        let remote = match command(
            processes,
            "bzr",
            &["info"],
            root,
            ExitStatusPolicy::RequireSuccess,
        ) {
            Ok(output) => parse_remote(&output),
            Err(CommandError::Failed) => None,
            Err(error) => return VcsResult::error("bzr", error.into()),
        };
        let Some(remote) = remote else {
            return VcsResult::error("bzr", VcsError::NoRemote);
        };
        let remote = normalize_local_remote(remote);
        let revision = match command(
            processes,
            "bzr",
            &["revno"],
            root,
            ExitStatusPolicy::RequireSuccess,
        ) {
            Ok(output) => match output.lines().next_back().map(str::trim) {
                Some(value) if !value.is_empty() => Some(value.to_owned()),
                _ => None,
            },
            Err(CommandError::Failed) => None,
            Err(error) => return VcsResult::error("bzr", error.into()),
        };
        let Some(revision) = revision else {
            return VcsResult::error("bzr", VcsError::NoRemote);
        };
        build_requirement(VcsRequirement {
            vcs: "bzr",
            remote: &remote,
            commit: &revision,
            package,
            location,
            root,
            always_prefix: false,
            include_subdirectory: false,
        })
    }
}

fn parse_remote(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let line = line.trim();
        ["checkout of branch: ", "parent branch: "]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
    })
}
