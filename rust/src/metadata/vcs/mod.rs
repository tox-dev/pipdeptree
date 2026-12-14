use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::process::ProcessRunner;

mod bzr;
mod git;
mod hg;
mod shared;
mod svn;

use super::requirement_url;
use shared::{VcsError, VcsResult, owned_like, path_url, reset_stall_budget};

// One backend per supported VCS. Adding a system means adding its module and one entry here; the
// dispatch, cache reset, and innermost-root selection all iterate this slice.
trait Vcs {
    fn marker(&self) -> &'static str;
    fn accepts_file(&self, _path: &Path) -> bool {
        false
    }
    fn requirement(
        &self,
        processes: &dyn ProcessRunner,
        location: &Path,
        package: &str,
        root: &Path,
    ) -> VcsResult;
    // Per-run caches keyed by repository root; only backends that resolve shared state override it.
    fn reset_cache(&self) {}
}

const BACKENDS: &[&dyn Vcs] = &[&git::Git, &hg::Hg, &svn::Svn, &bzr::Bzr];

thread_local! {
    static MISSING_CHECKOUTS: RefCell<HashSet<OsString>> = RefCell::new(HashSet::new());
}

pub fn reset_caches() {
    MISSING_CHECKOUTS.with_borrow_mut(HashSet::clear);
    reset_stall_budget();
    for backend in BACKENDS {
        backend.reset_cache();
    }
}

pub(super) fn editable_requirement(
    processes: &dyn ProcessRunner,
    location: &Path,
    package: &str,
    version: &str,
) -> String {
    // VCS commands use the live checkout, so its marker and ownership must be checked each time.
    let checkout = MISSING_CHECKOUTS.with_borrow_mut(|missing| {
        if missing.contains(location.as_os_str()) {
            return None;
        }
        let checkout = discover_checkout(location);
        if checkout.is_none() {
            missing.insert(location.as_os_str().to_owned());
        }
        checkout
    });
    let Some((root, backend)) = checkout else {
        return format!(
            "# Editable install with no version control ({package}=={version})\n-e {}",
            requirement_location(location)
        );
    };
    format_result(
        location,
        package,
        version,
        backend.requirement(processes, location, package, &root),
    )
}

fn discover_checkout(location: &Path) -> Option<(PathBuf, &'static dyn Vcs)> {
    // A verbatim Windows path would leak into file URLs and is no path git can open.
    let location = dunce::canonicalize(location).ok()?;
    let mut rejected = [false; BACKENDS.len()];
    for directory in location.ancestors() {
        for (rejected, backend) in rejected
            .iter_mut()
            .zip(BACKENDS)
            .rev()
            .filter(|(rejected, _)| !**rejected)
        {
            let candidate = directory.join(backend.marker());
            let Ok(metadata) = candidate.symlink_metadata() else {
                continue;
            };
            if metadata.is_symlink() {
                *rejected = true;
                continue;
            }
            let marked =
                metadata.is_dir() || (metadata.is_file() && backend.accepts_file(&candidate));
            let trusted = marked && owned_like(&candidate, &location);
            // An outer checkout of this backend cannot bypass a refused inner marker.
            *rejected = marked && !trusted;
            if trusted {
                return Some((directory.to_path_buf(), *backend));
            }
        }
    }
    None
}

fn format_result(location: &Path, package: &str, version: &str, result: VcsResult) -> String {
    if let Some(requirement) = result.requirement {
        return format!("-e {}", requirement_url(&requirement));
    }
    let comment = match result.error {
        VcsError::NoRemote => Some(format!(
            "# Editable {} install with no remote ({package}=={version})",
            result.name
        )),
        VcsError::InvalidRemote => Some(format!(
            "# Editable {} install ({package}=={version}) with either a deleted local remote or invalid URI:",
            result.name
        )),
        VcsError::TimedOut => Some(format!(
            "# Editable {} install whose lookup timed out ({package}=={version})",
            result.name
        )),
        VcsError::None | VcsError::CommandNotFound => None,
    };
    let location = requirement_location(location);
    comment.map_or_else(
        || format!("-e {location}"),
        |comment| format!("{comment}\n-e {location}"),
    )
}

// pip decodes a file URL back to the path, so a location that needs encoding becomes one. pip splits
// an option line with POSIX shlex, which drops every backslash and with it each Windows path
// separator (pypa/pip#10121), so a location holding one becomes a URL too. A legacy link may name a
// relative target, which the link lookup resolved against the working directory.
fn requirement_location(location: &Path) -> String {
    let display = location.display().to_string();
    let encoded = requirement_url(&display);
    if encoded == display && !display.contains('\\') {
        return display;
    }
    std::path::absolute(location)
        .ok()
        .and_then(|path| path_url(&path))
        .unwrap_or(encoded)
}
