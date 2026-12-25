use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::str::FromStr;
use std::sync::{Arc, OnceLock};

use rayon::prelude::*;
// FxHash has no seed, so these aliases are for tables whose keys package metadata cannot choose,
// such as node indices. A table keyed by text from metadata (names, extras) spells out the
// standard library's randomly seeded one instead.
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use pep508_rs::pep440_rs::Version;
use pep508_rs::{MarkerEnvironment, Requirement, VersionOrUrl};
use url::Url;

use crate::marker::{Marker, split_requirement};
use crate::metadata::{
    Package, ResolvedDeclaration, ResolvedEdge, canonicalize_name, oversized_marker,
    oversized_requirement, parse_specifier,
};
use crate::options::ExtrasMode;

mod extras;
mod filter;
mod unique;

pub use filter::FilterSpec;
use unique::{UniqueDependencies, UniqueDependencyCache};

#[derive(Debug)]
pub struct Dependency {
    // Requires-Dist values and lock dependency names come from package authors. VerbatimUrl would
    // substitute ${NAME} with this process's environment, so plain Url keeps direct references as
    // written. A requirement fills one slot per extra that activates it, and those slots share it.
    pub requirement: Arc<Requirement<Url>>,
    // The marker as written. `requirement` is parsed without it, so this tells apart two entries
    // for the same requirement under different markers.
    condition: Arc<str>,
    pub target: Option<usize>,
    pub activated_by: Option<String>,
    pub declaration: Option<ResolvedDeclaration>,
    version_spec: OnceLock<Option<String>>,
    conflicting: OnceLock<bool>,
}

impl Clone for Dependency {
    fn clone(&self) -> Self {
        Self {
            requirement: self.requirement.clone(),
            condition: self.condition.clone(),
            target: self.target,
            activated_by: self.activated_by.clone(),
            declaration: self.declaration.clone(),
            version_spec: OnceLock::new(),
            conflicting: OnceLock::new(),
        }
    }
}

#[derive(Debug)]
pub struct Node {
    pub package: Package,
    dependencies: Vec<Dependency>,
    mandatory: Range<usize>,
    optional: BTreeMap<String, Range<usize>>,
    parsed_version: OnceLock<Option<Version>>,
}

#[derive(Debug)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub visible: Vec<bool>,
    pub global_extras: HashMap<usize, BTreeSet<String>>,
    requested_extras: HashMap<usize, BTreeSet<String>>,
    expanded: OnceLock<Vec<Vec<usize>>>,
    tree_groups: OnceLock<Vec<TreeGroups>>,
    reverse_edges: OnceLock<Vec<Vec<(usize, usize)>>>,
    cycles: OnceLock<Vec<Vec<usize>>>,
    unique_dependencies: OnceLock<UniqueDependencyCache>,
    pub warnings: Vec<String>,
    missing_filter: Option<filter::MissingFilter>,
}

pub struct Children<'a> {
    graph: &'a Graph,
    node: usize,
    indices: &'a [usize],
    position: usize,
}

pub enum ReverseRoot<'a> {
    Installed(usize),
    Missing {
        name: &'a str,
        parents: Vec<(usize, &'a Dependency)>,
    },
}

#[derive(Debug, Default)]
struct TreeGroups {
    base: Vec<usize>,
    optional: BTreeMap<String, Vec<usize>>,
}

#[derive(Debug, thiserror::Error)]
pub enum FilterError {
    #[error("No packages matched using the following patterns: {}", .0.join(", "))]
    Unmatched(Vec<String>),
    #[error("Cannot have --packages and --exclude contain the same entries")]
    Overlap,
}

impl Dependency {
    pub fn key(&self) -> &str {
        self.requirement.name.as_ref()
    }

    fn same_entry(&self, other: &Self) -> bool {
        self.requirement == other.requirement && self.condition == other.condition
    }

    pub fn version_spec(&self) -> Option<String> {
        self.version_spec
            .get_or_init(|| {
                if let Some(declaration) = &self.declaration {
                    return (!declaration.dependency_specifier.is_empty())
                        .then(|| declaration.dependency_specifier.clone());
                }
                match &self.requirement.version_or_url {
                    Some(VersionOrUrl::VersionSpecifier(specifiers)) if !specifiers.is_empty() => {
                        Some(specifiers.to_string().replace(", ", ","))
                    }
                    _ => None,
                }
            })
            .clone()
    }

    pub fn activating_extras(&self) -> Option<String> {
        self.declaration.as_ref().map_or_else(
            || self.activated_by.clone(),
            |declaration| {
                (!declaration.required_for_parent_extras.is_empty())
                    .then(|| declaration.required_for_parent_extras.join(","))
            },
        )
    }

    pub fn requested_extras(&self) -> BTreeSet<String> {
        if let Some(declaration) = &self.declaration {
            return declaration.dependency_extras.iter().cloned().collect();
        }
        self.requirement
            .extras
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    pub fn is_conflicting(&self, graph: &Graph) -> bool {
        *self.conflicting.get_or_init(|| {
            let Some(target) = self.target else {
                return true;
            };
            let Some(VersionOrUrl::VersionSpecifier(specifiers)) = &self.requirement.version_or_url
            else {
                return false;
            };
            graph
                .parsed_version(target)
                .is_none_or(|version| !specifiers.contains(version))
        })
    }

    pub fn installed_version<'a>(&self, graph: &'a Graph) -> Option<&'a str> {
        self.target
            .map(|target| graph.nodes[target].package.version.as_str())
    }
}

impl Graph {
    pub fn new(
        mut packages: Vec<Package>,
        mut resolved_edges: Option<std::collections::HashMap<String, Vec<ResolvedEdge>>>,
        marker: &MarkerEnvironment,
        extras_mode: ExtrasMode,
    ) -> Self {
        packages.sort_by(|left, right| left.key.cmp(&right.key));
        let index = packages
            .iter()
            .enumerate()
            .map(|(position, package)| (package.key.clone(), position))
            .collect::<std::collections::HashMap<_, _>>();
        let mut warnings = Vec::new();
        let nodes = packages
            .into_iter()
            .map(|package| {
                let edges = resolved_edges
                    .as_mut()
                    .and_then(|edges| edges.remove(&package.key));
                Self::build_node(package, edges, marker, &index, &mut warnings)
            })
            .collect::<Vec<_>>();
        let mut graph = Self {
            visible: vec![true; nodes.len()],
            nodes,
            global_extras: HashMap::default(),
            requested_extras: HashMap::default(),
            expanded: OnceLock::new(),
            tree_groups: OnceLock::new(),
            reverse_edges: OnceLock::new(),
            cycles: OnceLock::new(),
            unique_dependencies: OnceLock::new(),
            warnings,
            missing_filter: None,
        };
        if extras_mode != ExtrasMode::None {
            graph.collect_requested_extras();
        }
        if extras_mode == ExtrasMode::Active {
            graph.activate_satisfied_extras();
        }
        graph
    }

    fn build_node(
        mut package: Package,
        resolved_edges: Option<Vec<ResolvedEdge>>,
        marker: &MarkerEnvironment,
        index: &std::collections::HashMap<String, usize>,
        warnings: &mut Vec<String>,
    ) -> Node {
        let mut mandatory = Vec::new();
        let mut optional = BTreeMap::<String, Vec<Dependency>>::new();
        let resolved = resolved_edges.is_some();
        if let Some(edges) = resolved_edges {
            mandatory.extend(edges.into_iter().map(|edge| {
                Dependency {
                    requirement: Arc::new(
                        Requirement::<Url>::from_str(&edge.child)
                            .expect("nab dependency names are valid PEP 508 names"),
                    ),
                    condition: Arc::from(""),
                    target: index.get(&edge.child).copied(),
                    activated_by: None,
                    declaration: edge.declaration,
                    version_spec: OnceLock::new(),
                    conflicting: OnceLock::new(),
                }
            }));
        }
        let requires = if resolved {
            Vec::new()
        } else {
            std::mem::take(&mut package.requires)
        };
        for raw in requires {
            // pep508_rs would fold the marker into a decision diagram that its length does not
            // bound, so pep508_rs parses the requirement without it.
            let (specifier, condition) = split_requirement(&raw);
            let outcome = match condition {
                None => Some(Marker::ALWAYS),
                Some(condition) if oversized_marker(condition) => None,
                Some(condition) => Marker::parse(condition, Some(marker)),
            };
            let Some((requirement, outcome)) = (!oversized_requirement(&raw))
                .then_some(specifier)
                .and_then(|specifier| parse_specifier::<Url>(specifier).ok())
                .zip(outcome)
            else {
                warnings.push(format!(
                    "Invalid requirement found in {}: {raw}",
                    package.name
                ));
                continue;
            };
            let dependency = Dependency {
                target: index.get(requirement.name.as_ref()).copied(),
                requirement: Arc::new(requirement),
                condition: Arc::from(condition.map_or("", str::trim)),
                activated_by: None,
                declaration: None,
                version_spec: OnceLock::new(),
                conflicting: OnceLock::new(),
            };
            if outcome.applies {
                mandatory.push(dependency);
                continue;
            }
            // The requirement's own marker names the extras that can activate it; an extra
            // referenced only here still counts, since Provides-Extra is descriptive metadata.
            for extra_name in outcome.flipped_by {
                let mut dependency = dependency.clone();
                let extra = extra_name.to_string();
                dependency.activated_by = Some(extra.clone());
                optional.entry(extra).or_default().push(dependency);
            }
        }
        mandatory.sort_by(|left, right| left.key().cmp(right.key()));
        if !resolved {
            mandatory.dedup_by(|left, right| left.same_entry(right));
        }
        for dependencies in optional.values_mut() {
            dependencies.sort_by(|left, right| left.key().cmp(right.key()));
            dependencies.dedup_by(|left, right| left.same_entry(right));
        }
        let mandatory_end = mandatory.len();
        let mut dependencies = mandatory;
        let optional = optional
            .into_iter()
            .map(|(extra, values)| {
                let start = dependencies.len();
                dependencies.extend(values);
                (extra, start..dependencies.len())
            })
            .collect();
        Node {
            package,
            dependencies,
            mandatory: 0..mandatory_end,
            optional,
            parsed_version: OnceLock::new(),
        }
    }

    pub fn validate(&mut self) {
        self.collect_validation_warnings();
    }

    // Each incoming requirement can request a different subset of extras. Caching a full list
    // per subset would copy the mandatory requirements and any shared extras into every list.
    pub(super) fn tree_children(
        &self,
        index: usize,
        incoming: Option<&Dependency>,
        mut include: impl FnMut(usize) -> bool,
    ) -> Vec<&Dependency> {
        let groups = &self.tree_groups.get_or_init(|| {
            self.nodes
                .iter()
                .enumerate()
                .map(|(node, package)| self.group_children(node, package))
                .collect()
        })[index];
        let mut children = Vec::new();
        let mut add = |slots: &[usize]| {
            // Nonempty groups have disjoint slots, so the first identifies the whole group.
            if let Some(&first) = slots.first()
                && include(first)
            {
                children.extend(
                    slots
                        .iter()
                        .map(|&slot| &self.nodes[index].dependencies[slot]),
                );
            }
        };
        add(&groups.base);
        let requested = incoming.map(Dependency::requested_extras);
        if let Some(extras) = requested
            .as_ref()
            .or_else(|| self.requested_extras.get(&index))
        {
            for extra in extras {
                if let Some(slots) = groups.optional.get(extra) {
                    add(slots);
                }
            }
        }
        children.sort_by_key(|dependency| (dependency.key(), &dependency.activated_by));
        children
    }

    fn group_children(&self, node: usize, package: &Node) -> TreeGroups {
        let mut groups = TreeGroups::default();
        for (slot, dependency) in package.dependencies.iter().enumerate() {
            if dependency
                .target
                .is_some_and(|target| !self.visible[target])
            {
                continue;
            }
            if let Some(extra) = &dependency.activated_by {
                if dependency.target.is_none() {
                    continue;
                }
                if !self.extra_is_global(node, extra) {
                    groups.optional.entry(extra.clone()).or_default().push(slot);
                    continue;
                }
            }
            groups.base.push(slot);
        }
        groups
    }

    pub(super) fn expanded_children(&self, index: usize) -> Children<'_> {
        Children {
            graph: self,
            node: index,
            indices: &self.expanded_children_cache()[index],
            position: 0,
        }
    }

    // Installed sizes read each package's RECORD and stat every file, so warm the per-package
    // caches across cores before a size-consuming render walks them one at a time.
    pub fn warm_sizes(&self) {
        self.visible_indices()
            .collect::<Vec<_>>()
            .par_iter()
            .for_each(|&index| {
                self.nodes[index].package.size();
            });
    }

    pub fn parents(&self, child: usize) -> Vec<(usize, &Dependency)> {
        self.parents_for(child, None)
    }

    pub fn parents_for(
        &self,
        child: usize,
        required_extras: Option<&BTreeSet<String>>,
    ) -> Vec<(usize, &Dependency)> {
        let mut result = Vec::new();
        // Nodes sort by key at construction, so ascending parent indices are already key order.
        for (parent, slot) in &self.reverse_edges()[child] {
            if !self.visible[*parent] {
                continue;
            }
            let dependency = &self.nodes[*parent].dependencies[*slot];
            if required_extras.is_none_or(|extras| {
                dependency.declaration.as_ref().map_or_else(
                    || {
                        dependency
                            .requirement
                            .extras
                            .iter()
                            .any(|candidate| extras.contains(candidate.as_ref()))
                    },
                    |declaration| {
                        declaration
                            .dependency_extras
                            .iter()
                            .any(|extra| extras.contains(extra))
                    },
                )
            }) {
                result.push((*parent, dependency));
            }
        }
        result
    }

    fn reverse_edges(&self) -> &[Vec<(usize, usize)>] {
        self.reverse_edges.get_or_init(|| {
            let mut edges = vec![Vec::new(); self.nodes.len()];
            for parent in 0..self.nodes.len() {
                for slot in &self.expanded_children_cache()[parent] {
                    if let Some(target) = self.nodes[parent].dependencies[*slot].target {
                        edges[target].push((parent, *slot));
                    }
                }
            }
            edges
        })
    }

    pub fn extra_is_global(&self, index: usize, extra: &str) -> bool {
        let Some(extras) = self.global_extras.get(&index) else {
            return false;
        };
        extras.contains(&canonicalize_name(extra))
    }

    // Uninstalled requirements have no node, yet every renderer must still show them and the
    // packages that need them.
    pub fn missing_dependents(&self) -> BTreeMap<&str, Vec<(usize, &Dependency)>> {
        let mut missing = BTreeMap::<&str, Vec<(usize, &Dependency)>>::new();
        for parent in self.visible_indices() {
            for dependency in self.expanded_children(parent) {
                if dependency.target.is_none() {
                    missing
                        .entry(dependency.key())
                        .or_default()
                        .push((parent, dependency));
                }
            }
        }
        if let Some(filter) = &self.missing_filter {
            missing.retain(|name, _| filter.keeps(name));
        }
        for parents in missing.values_mut() {
            parents.sort_by(|(left, _), (right, _)| {
                self.nodes[*left]
                    .package
                    .key
                    .cmp(&self.nodes[*right].package.key)
            });
        }
        missing
    }

    pub fn reverse_roots(&self, list_all: bool) -> Vec<ReverseRoot<'_>> {
        let missing = self.missing_dependents();
        // A package shown beneath a missing root is a branch, not a root of its own.
        let missing_parents = missing
            .values()
            .flat_map(|parents| parents.iter().map(|(parent, _)| *parent))
            .collect::<HashSet<_>>();
        let mut missing = missing.into_iter().peekable();
        let mut result = Vec::new();
        for index in self
            .roots_below(true, list_all, &missing_parents)
            .into_iter()
            .filter(|index| list_all || !missing_parents.contains(index))
        {
            let key = self.nodes[index].package.key.as_str();
            while missing.peek().is_some_and(|(name, _)| *name < key) {
                let (name, parents) = missing.next().expect("peek confirmed a next entry");
                result.push(ReverseRoot::Missing { name, parents });
            }
            result.push(ReverseRoot::Installed(index));
        }
        result.extend(missing.map(|(name, parents)| ReverseRoot::Missing { name, parents }));
        result
    }

    fn parsed_version(&self, index: usize) -> Option<&Version> {
        self.nodes[index]
            .parsed_version
            .get_or_init(|| Version::from_str(&self.nodes[index].package.version).ok())
            .as_ref()
    }

    // Uniqueness is judged against the full environment, not the filtered view: a package
    // still needed by a hidden dependent is not removable.
    pub(crate) fn unique_dependencies(&self, index: usize) -> UniqueDependencies<'_> {
        let cache = self
            .unique_dependencies
            .get_or_init(|| UniqueDependencyCache::new(self));
        UniqueDependencies::new(self, cache, index)
    }

    // A package that requests an extra of itself, as `dask[dataframe]` does, does not keep itself
    // installed, so that edge is left out.
    fn active_targets(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        self.expanded_children_cache()[index]
            .iter()
            .filter_map(move |slot| self.nodes[index].dependencies[*slot].target)
            .filter(move |target| *target != index)
    }

    pub fn roots(&self, reverse: bool, list_all: bool) -> Vec<usize> {
        self.roots_below(reverse, list_all, &HashSet::default())
    }

    // `shown` holds packages already rendered under another entry, such as the dependents of a
    // missing requirement in reverse mode; what they reach needs no root of its own.
    fn roots_below(&self, reverse: bool, list_all: bool, shown: &HashSet<usize>) -> Vec<usize> {
        let visible = self.visible_indices().collect::<Vec<_>>();
        if list_all {
            return visible;
        }
        let branch = if reverse {
            self.visible_indices()
                .flat_map(|child| self.parents(child).into_iter().map(|(parent, _)| parent))
                .collect::<HashSet<_>>()
        } else {
            self.visible_indices()
                .flat_map(|parent| {
                    self.expanded_children(parent)
                        .filter_map(|dependency| dependency.target)
                })
                .collect::<HashSet<_>>()
        };
        let mut roots = visible
            .iter()
            .copied()
            .filter(|index| !branch.contains(index))
            .collect::<Vec<_>>();
        // Cycle members all sit in `branch`, so a cycle that no root reaches would vanish; each
        // unreached component lists all of its members as roots.
        let mut reached = vec![false; self.nodes.len()];
        self.mark_into(roots.iter().chain(shown).copied(), reverse, &mut reached);
        if visible.iter().all(|index| reached[*index]) {
            return roots;
        }
        let mut components = self.components();
        if reverse {
            components.reverse();
        }
        // Components come dependents first, so an unreached one met here has no unreached
        // component above it.
        for component in components {
            if !reached[component[0]] {
                self.mark_into(component.iter().copied(), reverse, &mut reached);
                roots.extend(component);
            }
        }
        roots.sort_unstable();
        roots
    }

    pub fn visible_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.visible
            .iter()
            .enumerate()
            .filter_map(|(index, visible)| visible.then_some(index))
    }

    pub fn missing_dependencies(&self) -> usize {
        self.visible_indices()
            .flat_map(|index| self.expanded_children(index))
            .filter(|dependency| dependency.installed_version(self).is_none())
            .map(Dependency::key)
            .collect::<std::collections::HashSet<_>>()
            .len()
    }

    pub fn conflicts(&self) -> (usize, usize) {
        let mut packages = HashSet::default();
        let mut edges = 0;
        for parent in self.visible_indices() {
            for dependency in self.expanded_children(parent) {
                if dependency.is_conflicting(self) {
                    packages.insert(parent);
                    edges += 1;
                }
            }
        }
        (packages.len(), edges)
    }

    pub fn cycle_count(&self) -> usize {
        self.cycles().iter().map(Vec::len).sum()
    }

    fn cycles(&self) -> &[Vec<usize>] {
        self.cycles.get_or_init(|| {
            self.components()
                .into_iter()
                .filter(|component| {
                    component.len() > 1
                        || self
                            .expanded_children(component[0])
                            .any(|dependency| dependency.target == Some(component[0]))
                })
                .collect()
        })
    }

    // Groups of packages that all reach one another (SCCs), each ahead of the groups it depends on.
    pub(crate) fn components(&self) -> Vec<Vec<usize>> {
        let mut outgoing = vec![Vec::new(); self.nodes.len()];
        let mut incoming = vec![Vec::new(); self.nodes.len()];
        for parent in self.visible_indices() {
            for child in self
                .expanded_children(parent)
                .filter_map(|dependency| dependency.target)
                .filter(|child| self.visible[*child])
            {
                outgoing[parent].push(child);
                incoming[child].push(parent);
            }
        }

        let mut visited = vec![false; self.nodes.len()];
        let mut order = Vec::new();
        for start in self.visible_indices() {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut stack = vec![(start, 0)];
            while let Some((node, next_child)) = stack.last_mut() {
                if *next_child == outgoing[*node].len() {
                    order.push(*node);
                    stack.pop();
                    continue;
                }
                let child = outgoing[*node][*next_child];
                *next_child += 1;
                if !visited[child] {
                    visited[child] = true;
                    stack.push((child, 0));
                }
            }
        }

        visited.fill(false);
        let mut result = Vec::new();
        while let Some(start) = order.pop() {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut component = Vec::new();
            let mut stack = vec![start];
            while let Some(node) = stack.pop() {
                component.push(node);
                for parent in &incoming[node] {
                    if !visited[*parent] {
                        visited[*parent] = true;
                        stack.push(*parent);
                    }
                }
            }
            result.push(component);
        }
        result
    }

    fn cycle_chain(&self, component: &[usize]) -> String {
        let members = component.iter().copied().collect::<HashSet<_>>();
        let start = component
            .iter()
            .copied()
            .min_by_key(|index| &self.nodes[*index].package.key)
            .expect("cycle components are never empty");
        let mut path = vec![start];
        let mut visited = HashSet::default();
        visited.insert(start);
        self.extend_cycle(start, &members, &mut visited, &mut path);
        path.push(start);
        path.iter()
            .map(|index| self.nodes[*index].package.key.as_str())
            .collect::<Vec<_>>()
            .join(" => ")
    }

    // An explicit stack instead of recursion: a cycle can span every package in the input.
    fn extend_cycle(
        &self,
        start: usize,
        members: &HashSet<usize>,
        visited: &mut HashSet<usize>,
        path: &mut Vec<usize>,
    ) {
        let mut stack = vec![self.expanded_children(start)];
        while let Some(children) = stack.last_mut() {
            match children
                .filter_map(|dependency| dependency.target)
                .find(|child| members.contains(child))
            {
                Some(child) if child == start => return,
                Some(child) => {
                    if visited.insert(child) {
                        path.push(child);
                        stack.push(self.expanded_children(child));
                    }
                }
                None => {
                    stack.pop();
                    path.pop();
                }
            }
        }
    }

    fn selected_children(&self, index: usize, incoming_extras: &BTreeSet<String>) -> Vec<usize> {
        let node = &self.nodes[index];
        let global = self.global_extras.get(&index);
        if incoming_extras.is_empty() && global.is_none() {
            return node.mandatory.clone().collect();
        }
        let mut result = node.mandatory.clone().collect::<Vec<_>>();
        for (extra, range) in &node.optional {
            if incoming_extras.contains(extra)
                || global.is_some_and(|extras| extras.contains(extra))
            {
                result.extend(
                    range
                        .clone()
                        .filter(|dependency| node.dependencies[*dependency].target.is_some()),
                );
            }
        }
        result.sort_by(|left, right| {
            let left = &node.dependencies[*left];
            let right = &node.dependencies[*right];
            left.key()
                .cmp(right.key())
                .then_with(|| left.activated_by.cmp(&right.activated_by))
        });
        result
    }

    fn expanded_children_cache(&self) -> &[Vec<usize>] {
        self.expanded.get_or_init(|| {
            Vec::from_fn(self.nodes.len(), |index| {
                self.requested_extras.get(&index).map_or_else(
                    || self.selected_children(index, &BTreeSet::new()),
                    |extras| self.selected_children(index, extras),
                )
            })
        })
    }

    fn collect_validation_warnings(&mut self) {
        for index in 0..self.nodes.len() {
            let package = &self.nodes[index].package;
            let mut problems = Vec::new();
            for dependency in self.expanded_children(index) {
                if dependency.is_conflicting(self) {
                    problems.push(format!(
                        "{} [required: {}, installed: {}]",
                        dependency.key(),
                        dependency
                            .version_spec()
                            .unwrap_or_else(|| "Any".to_string()),
                        dependency.installed_version(self).unwrap_or("?")
                    ));
                }
            }
            if !problems.is_empty() {
                self.warnings.push(format!(
                    "{}=={}\n  - {}",
                    package.name,
                    package.version,
                    problems.join("\n  - ")
                ));
            }
        }
        let cycles = self.cycles();
        if !cycles.is_empty() {
            let chains = cycles
                .iter()
                .map(|component| self.cycle_chain(component))
                .collect::<Vec<_>>();
            self.warnings.push(format!(
                "Cyclic dependencies found:\n  {}",
                chains.join("\n  ")
            ));
        }
    }
}

impl<'a> Iterator for Children<'a> {
    type Item = &'a Dependency;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(index) = self.indices.get(self.position) {
            self.position += 1;
            let dependency = &self.graph.nodes[self.node].dependencies[*index];
            if dependency
                .target
                .is_none_or(|target| self.graph.visible[target])
            {
                return Some(dependency);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.indices.len() - self.position))
    }
}
