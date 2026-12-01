use std::ops::Range;
use std::sync::OnceLock;

use rustc_hash::FxHashMap as HashMap;

use super::Graph;

// Removing a package orphans the dependencies only it keeps installed, and those orphan theirs in
// turn. Two such sets either nest or stay apart, so one ordering of the packages holds all of them:
// `order` puts every package directly ahead of everything its removal orphans, and a package's span
// covers that run. A set kept per package would take quadratic space on a long chain.
#[derive(Debug)]
pub(super) struct UniqueDependencyCache {
    order: Vec<usize>,
    // Packages that orphan each other (a cycle nothing else depends on) lead one span together.
    spans: Vec<Range<usize>>,
    // Installed size of a span, kept at the position the span starts at.
    sizes: Vec<OnceLock<u64>>,
}

#[derive(Clone, Copy)]
pub struct UniqueDependencies<'a> {
    graph: &'a Graph,
    cache: &'a UniqueDependencyCache,
    index: usize,
}

// The removal of one package, followed until nothing else loses its last dependent.
struct Removal {
    // The package itself, joined by the ones whose removals led to this one when it orphans them
    // back.
    members: Vec<usize>,
    orphaned: Vec<usize>,
    // Finished removals this one contains whole.
    nested: Vec<usize>,
    // How many dependents each package has lost to this removal without being orphaned by it.
    lost: HashMap<usize, usize>,
}

// A finished removal: the packages that orphan each other, the removals nested in it and how many
// packages that makes.
#[derive(Default)]
struct Group {
    members: Vec<usize>,
    nested: Vec<usize>,
    len: usize,
}

impl Removal {
    fn new(graph: &Graph, index: usize, dependents: &[usize]) -> Self {
        let mut removal = Self {
            members: vec![index],
            orphaned: Vec::new(),
            nested: Vec::new(),
            lost: HashMap::default(),
        };
        for target in graph.active_targets(index) {
            removal.lose(target, 1, dependents);
        }
        removal
    }

    fn lose(&mut self, target: usize, edges: usize, dependents: &[usize]) {
        let lost = self.lost.entry(target).or_default();
        *lost += edges;
        if *lost == dependents[target] {
            self.lost.remove(&target);
            self.orphaned.push(target);
        }
    }

    // Walking the smaller map keeps the total work near linear however deep the removals nest.
    fn lose_all(&mut self, mut lost: HashMap<usize, usize>, dependents: &[usize]) {
        if lost.len() > self.lost.len() {
            std::mem::swap(&mut lost, &mut self.lost);
        }
        for (target, edges) in lost {
            self.lose(target, edges, dependents);
        }
    }

    fn merge(&mut self, other: Self, dependents: &[usize]) {
        self.members.extend(other.members);
        self.orphaned.extend(other.orphaned);
        self.nested.extend(other.nested);
        self.lose_all(other.lost, dependents);
    }
}

impl UniqueDependencyCache {
    // Every package's removal is followed once, and a removal that orphans a package takes over
    // that package's finished removal instead of walking it again.
    pub(super) fn new(graph: &Graph) -> Self {
        let count = graph.nodes.len();
        let mut dependents = vec![0_usize; count];
        for parent in 0..count {
            for target in graph.active_targets(parent) {
                dependents[target] += 1;
            }
        }
        let mut visited = vec![false; count];
        let mut groups = Vec::from_fn(count, |_| Group::default());
        // What a finished removal took from packages outside it, kept until a removal contains it.
        let mut finished = Vec::from_fn(count, |_| None::<HashMap<usize, usize>>);
        for start in 0..count {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut stack = vec![Removal::new(graph, start, &dependents)];
            while let Some(mut removal) = stack.pop() {
                let Some(orphan) = removal.orphaned.pop() else {
                    let root = removal.members[0];
                    let nested = removal.nested.iter().map(|nested| groups[*nested].len);
                    groups[root].len = removal.members.len() + nested.sum::<usize>();
                    groups[root].members = removal.members;
                    groups[root].nested = removal.nested;
                    if let Some(outer) = stack.last_mut() {
                        outer.nested.push(root);
                        outer.lose_all(removal.lost, &dependents);
                    } else {
                        finished[root] = Some(removal.lost);
                    }
                    continue;
                };
                // A package is orphaned only once, when its last dependent goes. So an orphan's own
                // removal is one that finished with nothing containing it, or has not begun, or is
                // the one under way for `start`: every removal stacked above that one began with a
                // package the one beneath had orphaned. The last of them orphaning `start` then
                // means they all orphan each other.
                if orphan == start {
                    for outer in std::mem::take(&mut stack) {
                        removal.merge(outer, &dependents);
                    }
                } else if let Some(lost) = finished[orphan].take() {
                    removal.nested.push(orphan);
                    removal.lose_all(lost, &dependents);
                } else {
                    visited[orphan] = true;
                    stack.push(removal);
                    removal = Removal::new(graph, orphan, &dependents);
                }
                stack.push(removal);
            }
        }

        let mut order = vec![0; count];
        let mut spans = vec![0..0; count];
        let mut next_root = 0;
        for root in (0..count).filter(|root| finished[*root].is_some()) {
            let mut stack = vec![(root, next_root)];
            next_root += groups[root].len;
            while let Some((root, start)) = stack.pop() {
                let group = &groups[root];
                let mut next = start;
                for member in &group.members {
                    order[next] = *member;
                    spans[*member] = start..start + group.len;
                    next += 1;
                }
                for nested in &group.nested {
                    stack.push((*nested, next));
                    next += groups[*nested].len;
                }
            }
        }
        Self {
            order,
            spans,
            sizes: Vec::from_fn(count, |_| OnceLock::new()),
        }
    }

    fn leads(&self, start: usize, position: usize) -> bool {
        self.spans[self.order[position]].start == start
    }

    // A span's size is the size of the packages leading it plus the spans nested in it. `outer`
    // stands in for recursion, since a chain nests as deep as it is long. Sizes wrap like the sum
    // over a set did, so taking one package back out of a span stays exact.
    fn size(&self, graph: &Graph, start: usize) -> u64 {
        if let Some(size) = self.sizes[start].get() {
            return *size;
        }
        let mut outer = Vec::new();
        let (mut head, mut position, mut size) = (start, start, 0_u64);
        loop {
            if position == self.spans[self.order[head]].end {
                self.sizes[head].get_or_init(|| size);
                let Some((outer_head, outer_size)) = outer.pop() else {
                    return size;
                };
                (head, size) = (outer_head, size.wrapping_add(outer_size));
                continue;
            }
            let index = self.order[position];
            if self.leads(head, position) {
                size = size.wrapping_add(graph.nodes[index].package.size());
                position += 1;
            } else if let Some(nested) = self.sizes[position].get() {
                size = size.wrapping_add(*nested);
                position = self.spans[index].end;
            } else {
                outer.push((head, size));
                (head, size) = (position, 0);
            }
        }
    }
}

impl<'a> UniqueDependencies<'a> {
    pub(super) const fn new(
        graph: &'a Graph,
        cache: &'a UniqueDependencyCache,
        index: usize,
    ) -> Self {
        Self {
            graph,
            cache,
            index,
        }
    }

    fn span(self) -> Range<usize> {
        self.cache.spans[self.index].clone()
    }

    pub(crate) fn len(self) -> usize {
        self.span().len() - 1
    }

    pub(crate) fn is_empty(self) -> bool {
        self.len() == 0
    }

    pub(crate) fn contains(self, index: usize) -> bool {
        let (span, other) = (self.span(), &self.cache.spans[index]);
        index != self.index && span.start <= other.start && other.end <= span.end
    }

    // Nodes sort by key at construction, so ascending indices are already key order.
    pub(crate) fn sorted(self) -> Vec<usize> {
        let mut result = self.cache.order[self.span()]
            .iter()
            .copied()
            .filter(|index| *index != self.index)
            .collect::<Vec<_>>();
        result.sort_unstable();
        result
    }

    pub(crate) fn size(self) -> u64 {
        let span = self.span();
        // Packages leading a span together orphan each other, so its size counts this one too.
        if span.len() > 1 && self.cache.leads(span.start, span.start + 1) {
            return self
                .cache
                .size(self.graph, span.start)
                .wrapping_sub(self.graph.nodes[self.index].package.size());
        }
        // Alone at the head of its span, the package orphans exactly the spans nested in it; adding
        // those up leaves its own files unread.
        let mut size = 0_u64;
        let mut position = span.start + 1;
        while position < span.end {
            size = size.wrapping_add(self.cache.size(self.graph, position));
            position = self.cache.spans[self.cache.order[position]].end;
        }
        size
    }
}
