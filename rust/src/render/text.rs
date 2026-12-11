use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use crate::Error;
use crate::graph::{Dependency, Graph, ReverseRoot};
use crate::options::{ComputedField, Options};
use crate::process::ProcessRunner;

use super::rich_text::{self, DependencyLabel, Status, VersionLabel};
use super::shared::{
    check_tree_depth, format_size, listed_above, required_version, reverse_required_extras,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum TextStyle {
    Plain,
    Unicode,
    Rich,
    Frozen,
}

pub(super) fn render(
    processes: &dyn ProcessRunner,
    graph: &Graph,
    options: &Options,
    style: TextStyle,
    color: bool,
) -> Result<String, Error> {
    let mut renderer = TreeRenderer {
        graph,
        options,
        processes,
        style,
        color,
        unicode: is_unicode(&options.encoding),
        root: None,
        path: HashSet::new(),
        expanded: HashMap::new(),
        suffixes: Vec::from_fn(graph.nodes.len(), |_| OnceCell::new()),
        lines: Vec::new(),
    };
    if options.reverse && style != TextStyle::Frozen {
        for root in graph.reverse_roots(options.all) {
            renderer.path.clear();
            renderer.expanded.clear();
            renderer.root = None;
            match root {
                ReverseRoot::Installed(index) => {
                    renderer.lines.push(renderer.root_label(index));
                    renderer.path.insert(index);
                    renderer.root = Some(index);
                    renderer.walk_reverse_parents(graph.parents(index), "", 0)?;
                }
                ReverseRoot::Missing { name, parents } => {
                    let version = "?";
                    renderer.lines.push(if style == TextStyle::Rich && color {
                        rich_text::root(name, version, "")
                    } else {
                        format!("{name}=={version}")
                    });
                    renderer.walk_reverse_parents(parents, "", 0)?;
                }
            }
        }
        return Ok(renderer.lines.join("\n"));
    }
    for root in graph.roots(options.reverse, options.all) {
        renderer.lines.push(renderer.root_label(root));
        renderer.path.clear();
        renderer.expanded.clear();
        renderer.path.insert(root);
        renderer.root = Some(root);
        if options.reverse {
            renderer.walk_reverse_parents(graph.parents(root), "", 0)?;
        } else {
            renderer.walk_forward(root, None, "", 0)?;
        }
    }
    Ok(renderer.lines.join("\n"))
}

enum Visit {
    Expand,
    Repeat { complete: bool },
}

struct TreeRenderer<'a> {
    graph: &'a Graph,
    options: &'a Options,
    processes: &'a dyn ProcessRunner,
    style: TextStyle,
    color: bool,
    unicode: bool,
    root: Option<usize>,
    path: HashSet<usize>,
    // A complete subtree covers any later visit, even one with more levels left.
    // Incomplete subtrees record the number of levels they had instead.
    expanded: HashMap<(usize, Option<BTreeSet<String>>), usize>,
    // A package appears on a line for every edge that reaches it, and building its suffix costs
    // the stored length of its metadata values, so each package builds it once per render.
    suffixes: Vec<OnceCell<String>>,
    lines: Vec<String>,
}

impl<'a> TreeRenderer<'a> {
    fn root_label(&self, index: usize) -> String {
        let package = &self.graph.nodes[index].package;
        if self.style == TextStyle::Frozen {
            return package.frozen(self.processes);
        }
        let suffix = self.suffix(index);
        if self.style == TextStyle::Rich && self.color {
            rich_text::root(&package.name, &package.version, suffix)
        } else {
            format!("{}=={}{suffix}", package.name, package.version)
        }
    }

    fn suffix(&self, index: usize) -> &str {
        self.suffixes[index].get_or_init(|| node_suffix(self.graph, index, self.options, ", "))
    }

    fn walk_forward(
        &mut self,
        parent: usize,
        incoming: Option<&'a Dependency>,
        prefix: &str,
        depth: usize,
    ) -> Result<bool, Error> {
        let mut children = incoming.map_or_else(
            || self.graph.expanded_children(parent),
            |incoming| self.graph.children(incoming),
        );
        if self.options.depth.is_some_and(|limit| depth >= limit) {
            return Ok(children.next().is_none());
        }
        let children = children.collect::<Vec<_>>();
        let unique = (self.style == TextStyle::Rich
            && self.options.computed.iter().any(|field| field.is_unique()))
        .then(|| self.graph.unique_dependencies(parent));
        if !children.is_empty() {
            check_tree_depth(depth + 1)?;
        }
        let mut complete = true;
        let count = children.len();
        for (position, dependency) in children.into_iter().enumerate() {
            let last = position + 1 == count;
            let extras = dependency.target.map(|_| dependency.requested_extras());
            let visit = dependency
                .target
                .map(|child| self.visit(child, dependency, extras.as_ref(), depth + 1));
            let repeated = matches!(visit, Some(Visit::Repeat { .. }))
                && self.graph.children(dependency).next().is_some();
            let label = self.dependency_label(
                dependency,
                dependency
                    .target
                    .is_some_and(|target| unique.is_some_and(|unique| unique.contains(target))),
            );
            self.lines.push(format!(
                "{}{label}{}",
                tree_prefix(prefix, self.style, last, self.color, self.unicode),
                self.repeat_marker(repeated)
            ));
            let Some(child) = dependency.target else {
                continue;
            };
            if let Some(Visit::Repeat { complete: shown }) = visit {
                complete &= shown || !repeated;
                continue;
            }
            // A line for a package the walk is below leaves it on the path for the outer line.
            let entered = self.path.insert(child);
            let next_prefix = format!("{}{}", prefix, continuation(self.style, last, self.unicode));
            let shown = self.walk_forward(child, Some(dependency), &next_prefix, depth + 1)?;
            complete &= shown;
            if shown && self.options.depth.is_some() {
                self.expanded.insert((child, extras), usize::MAX);
            }
            if entered {
                self.path.remove(&child);
            }
        }
        Ok(complete)
    }

    fn visit(
        &mut self,
        node: usize,
        dependency: &Dependency,
        extras: Option<&BTreeSet<String>>,
        depth: usize,
    ) -> Visit {
        let Some(levels) = self.options.depth.map_or(Some(usize::MAX), |limit| {
            limit.checked_sub(depth).filter(|levels| *levels > 0)
        }) else {
            return Visit::Expand;
        };
        if self.path.contains(&node)
            && listed_above(
                self.graph,
                self.options,
                self.root == Some(node),
                dependency,
                || {
                    self.expanded
                        .get(&(node, None))
                        .is_some_and(|shown| *shown >= levels)
                },
            )
        {
            // An ancestor other than the root may be cut short. A later visit outside its
            // path must still be able to reach the part hidden by the limit.
            return Visit::Repeat {
                complete: self.options.depth.is_none() || self.root == Some(node),
            };
        }
        let shown = self.expanded.entry((node, extras.cloned())).or_default();
        if *shown >= levels {
            return Visit::Repeat {
                complete: *shown == usize::MAX,
            };
        }
        *shown = levels;
        Visit::Expand
    }

    const fn repeat_marker(&self, repeated: bool) -> &'static str {
        if repeated && !matches!(self.style, TextStyle::Frozen) {
            " (*)"
        } else {
            ""
        }
    }

    fn walk_reverse_parents(
        &mut self,
        parents: Vec<(usize, &Dependency)>,
        prefix: &str,
        depth: usize,
    ) -> Result<bool, Error> {
        if self.options.depth.is_some_and(|limit| depth >= limit) {
            return Ok(parents.is_empty());
        }
        if !parents.is_empty() {
            check_tree_depth(depth + 1)?;
        }
        let mut complete = true;
        let count = parents.len();
        for (position, (parent, dependency)) in parents.into_iter().enumerate() {
            let last = position + 1 == count;
            let required_extras = reverse_required_extras(self.graph, parent, dependency);
            let visit = self.visit(parent, dependency, required_extras.as_ref(), depth + 1);
            let grandparents = self.graph.parents_for(parent, required_extras.as_ref());
            let repeated = matches!(visit, Visit::Repeat { .. }) && !grandparents.is_empty();
            self.lines.push(format!(
                "{}{}{}",
                tree_prefix(prefix, self.style, last, self.color, self.unicode),
                self.reverse_label(parent, dependency),
                self.repeat_marker(repeated)
            ));
            if let Visit::Repeat { complete: shown } = visit {
                complete &= shown || !repeated;
                continue;
            }
            let entered = self.path.insert(parent);
            let next_prefix = format!("{}{}", prefix, continuation(self.style, last, self.unicode));
            let shown = self.walk_reverse_parents(grandparents, &next_prefix, depth + 1)?;
            complete &= shown;
            if shown && self.options.depth.is_some() {
                self.expanded.insert((parent, required_extras), usize::MAX);
            }
            if entered {
                self.path.remove(&parent);
            }
        }
        Ok(complete)
    }

    fn reverse_label(&self, parent: usize, dependency: &Dependency) -> String {
        let package = &self.graph.nodes[parent].package;
        if self.style == TextStyle::Frozen {
            return package.frozen(self.processes);
        }
        let mut required = dependency.target.map_or_else(
            || dependency.key().to_string(),
            |target| self.graph.nodes[target].package.name.clone(),
        );
        if let Some(declaration) = &dependency.declaration
            && !declaration.dependency_extras.is_empty()
        {
            let _ = write!(required, "[{}]", declaration.dependency_extras.join(","));
        }
        if let Some(specifier) = dependency.version_spec() {
            required.push_str(&specifier);
        }
        if let Some(extra) = dependency.activating_extras() {
            let _ = write!(required, ", extra: {extra}");
        }
        let suffix = self.suffix(parent);
        if self.style == TextStyle::Rich && self.color {
            rich_text::reverse(&package.name, &package.version, &required, suffix)
        } else {
            format!(
                "{}=={} [requires: {required}]{suffix}",
                package.name, package.version
            )
        }
    }
}

impl TreeRenderer<'_> {
    fn dependency_label(&self, dependency: &Dependency, unique: bool) -> String {
        if self.style == TextStyle::Frozen {
            return dependency.target.map_or_else(
                || dependency.key().to_string(),
                |target| self.graph.nodes[target].package.frozen(self.processes),
            );
        }
        let installed = dependency.installed_version(self.graph).unwrap_or("?");
        let name = dependency.target.map_or_else(
            || dependency.key(),
            |target| self.graph.nodes[target].package.name.as_str(),
        );
        let name = dependency.declaration.as_ref().map_or_else(
            || name.to_string(),
            |declaration| {
                if declaration.dependency_extras.is_empty() {
                    name.to_string()
                } else {
                    format!("{name}[{}]", declaration.dependency_extras.join(","))
                }
            },
        );
        let activating_extras = dependency.activating_extras();
        let extra = activating_extras
            .as_ref()
            .map_or_default(|extra| format!(", extra: {extra}"));
        let detail = if self.options.resolved() {
            let required = dependency
                .declaration
                .as_ref()
                .map_or_default(|_| format!("required: {}, ", required_version(dependency)));
            if self.style == TextStyle::Rich {
                format!("{required}candidate: {installed}")
            } else {
                format!("{required}candidate: {installed}{extra}")
            }
        } else {
            let required = required_version(dependency);
            if self.style == TextStyle::Rich {
                format!("required: {required} installed: {installed}")
            } else {
                format!("required: {required}, installed: {installed}{extra}")
            }
        };
        let suffix = dependency.target.map_or("", |target| self.suffix(target));
        if self.style == TextStyle::Rich {
            let status = match (
                dependency.installed_version(self.graph).is_none(),
                dependency.is_conflicting(self.graph),
                unique,
            ) {
                (true, _, _) => Status::Error,
                (false, true, _) => Status::Warning,
                (false, false, _) => Status::Success,
            };
            if self.color {
                let required = (!self.options.resolved() || dependency.declaration.is_some())
                    .then(|| required_version(dependency));
                return rich_text::dependency(&DependencyLabel {
                    status,
                    unique,
                    unicode: self.unicode,
                    name: &name,
                    version: if self.options.resolved() {
                        VersionLabel::Candidate {
                            required: required.as_deref(),
                            candidate: installed,
                        }
                    } else {
                        VersionLabel::Installed {
                            required: required.as_deref().unwrap_or("Any"),
                            installed,
                        }
                    },
                    extra: activating_extras.as_deref(),
                    suffix,
                });
            }
            let marker = status_marker(status, self.unicode);
            let star = if unique {
                format!(" {}", star_marker(self.unicode))
            } else {
                String::new()
            };
            let extra = activating_extras
                .as_ref()
                .map_or_default(|extra| format!(" [extra: {extra}]"));
            format!("{marker}{star} {name} {detail}{extra}{suffix}")
        } else {
            format!("{name} [{detail}]{suffix}")
        }
    }
}

fn tree_prefix(prefix: &str, style: TextStyle, last: bool, color: bool, unicode: bool) -> String {
    let value = format!("{prefix}{}", branch(style, last, unicode));
    if style == TextStyle::Rich && color {
        rich_text::tree_prefix(&value)
    } else {
        value
    }
}

pub(super) const fn status_marker(status: Status, unicode: bool) -> &'static str {
    match (status, unicode) {
        (Status::Success, true) => "✓",
        (Status::Success, false) => "v",
        (Status::Warning, true) => "⚠",
        (Status::Warning, false) => "!",
        (Status::Error, true) => "✗",
        (Status::Error, false) => "x",
    }
}

pub(super) const fn star_marker(unicode: bool) -> &'static str {
    if unicode { "⭐" } else { "*" }
}

const fn branch(style: TextStyle, last: bool, unicode: bool) -> &'static str {
    match (style, last, unicode) {
        (TextStyle::Frozen, ..) => "  ",
        (TextStyle::Plain, ..) => "  - ",
        (TextStyle::Unicode, true, _) => "└── ",
        (TextStyle::Unicode, false, _) => "├── ",
        (TextStyle::Rich, true, true) => "┗━━ ",
        (TextStyle::Rich, false, true) => "┣━━ ",
        (TextStyle::Rich, true, false) => "`-- ",
        (TextStyle::Rich, false, false) => "+-- ",
    }
}

const fn continuation(style: TextStyle, last: bool, unicode: bool) -> &'static str {
    match (style, last, unicode) {
        (TextStyle::Frozen | TextStyle::Plain, ..) => "  ",
        (TextStyle::Unicode | TextStyle::Rich, true, _) => "    ",
        (TextStyle::Unicode, false, _) => "│   ",
        (TextStyle::Rich, false, true) => "┃   ",
        (TextStyle::Rich, false, false) => "|   ",
    }
}

pub(super) fn node_suffix(
    graph: &Graph,
    index: usize,
    options: &Options,
    separator: &str,
) -> String {
    let parts = node_suffix_parts(graph, index, options);
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(separator))
    }
}

pub(super) fn node_suffix_parts(graph: &Graph, index: usize, options: &Options) -> Vec<String> {
    let mut parts = options
        .metadata
        .iter()
        .flat_map(|field| graph.nodes[index].package.metadata(field))
        .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>();
    let unique = options
        .computed
        .iter()
        .any(|field| field.is_unique())
        .then(|| graph.unique_dependencies(index))
        .filter(|unique| !unique.is_empty());
    for field in &options.computed {
        match field {
            ComputedField::Size => parts.push(format_size(graph.nodes[index].package.size())),
            ComputedField::SizeRaw => parts.push(graph.nodes[index].package.size().to_string()),
            ComputedField::UniqueDepsCount if let Some(unique) = unique => {
                parts.push(format!("{} unique deps", unique.len()));
            }
            ComputedField::UniqueDepsNames if let Some(unique) = unique => parts.push(format!(
                "unique: {}",
                unique
                    .sorted()
                    .into_iter()
                    .map(|dependency| graph.nodes[dependency].package.key.as_str())
                    .collect::<Vec<_>>()
                    .join(" | ")
            )),
            ComputedField::UniqueDepsSize if let Some(unique) = unique => {
                parts.push(format!("unique size: {}", format_size(unique.size())));
            }
            ComputedField::UniqueDepsCount
            | ComputedField::UniqueDepsNames
            | ComputedField::UniqueDepsSize => {}
        }
    }
    parts
}

pub(super) fn is_unicode(encoding: &str) -> bool {
    matches!(
        encoding.to_ascii_lowercase().as_str(),
        "utf-8" | "utf-16" | "utf-32"
    )
}
