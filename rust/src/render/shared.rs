use std::collections::BTreeSet;

use crate::Error;
use crate::graph::{Dependency, Graph};
use crate::options::{ExtrasMode, Options};

pub(super) fn check_tree_depth(level: usize) -> Result<(), Error> {
    // The nested formats spend one stack frame per level, and a stack overflow kills the host
    // process without a message, so deeper trees fail with an error before the stack runs out.
    const MAX_TREE_DEPTH: usize = 200;
    if level > MAX_TREE_DEPTH {
        return Err(Error::message(format!(
            "dependency tree nests deeper than {MAX_TREE_DEPTH} levels, \
             render it with --output json"
        )));
    }
    Ok(())
}

pub(super) fn edge_label(dependency: &Dependency) -> String {
    let version = dependency
        .version_spec()
        .unwrap_or_else(|| "any".to_string());
    dependency
        .activating_extras()
        .map_or_else(|| version.clone(), |extra| format!("[{extra}] {version}"))
}

// The text and JSON trees both label an unconstrained requirement "Any" (distinct from the
// lowercase "any" the graph formats use on edges).
pub(super) fn required_version(dependency: &Dependency) -> String {
    dependency
        .version_spec()
        .unwrap_or_else(|| "Any".to_string())
}

// Whether a line for a package the walk is below closes a cycle, that is, whether the lines above
// already list what it would. Forward, any line for the package lists what an edge without extras
// selects, and the root lists the extras of every active edge, except with --extras none, where
// it lists only what a bare edge selects. In reverse, the root and a line no extra restricts list
// every dependent; `every_dependent` tells whether the walk printed such a line for the package.
pub(super) fn listed_above(
    graph: &Graph,
    options: &Options,
    root: bool,
    dependency: &Dependency,
    every_dependent: impl FnOnce() -> bool,
) -> bool {
    if options.reverse {
        root || every_dependent()
    } else {
        (root && options.extras != ExtrasMode::None) || !graph.extras_add_children(dependency)
    }
}

// A globally selected parent extra makes that parent reachable outside the reverse chain.
pub(super) fn reverse_required_extras(
    graph: &Graph,
    parent: usize,
    dependency: &Dependency,
) -> Option<BTreeSet<String>> {
    let extras: BTreeSet<String> = dependency.declaration.as_ref().map_or_else(
        || dependency.activated_by.iter().cloned().collect(),
        |declaration| {
            declaration
                .required_for_parent_extras
                .iter()
                .cloned()
                .collect()
        },
    );
    (!extras.is_empty()
        && !extras
            .iter()
            .any(|extra| graph.extra_is_global(parent, extra)))
    .then_some(extras)
}

pub(super) fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let bytes = u128::from(bytes);
    let mut divisor = 1024_u128;
    for unit in ["KB", "MB"] {
        let tenths = (bytes * 10 + divisor / 2) / divisor;
        // Rounding can carry a value just under the next unit to 1024.0, which is one of the next.
        if tenths < 10_240 {
            return format!("{}.{:01} {unit}", tenths / 10, tenths % 10);
        }
        divisor *= 1024;
    }
    let tenths = (bytes * 10 + divisor / 2) / divisor;
    format!("{}.{:01} GB", tenths / 10, tenths % 10)
}
