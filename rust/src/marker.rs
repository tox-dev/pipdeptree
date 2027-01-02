use std::collections::BTreeSet;

use pep508_rs::marker::{ExtraOperator, MarkerExpression, MarkerValueExtra};
use pep508_rs::{ExtraName, MarkerEnvironment, MarkerTree};

// pep508_rs folds a whole marker into one decision diagram while parsing it. The diagram can be
// exponentially larger than the marker, evaluating it walks every path through it, and its nodes
// stay interned until the process exits. A marker that a package author wrote therefore reaches
// pep508_rs one comparison at a time, and `and`, `or` and parentheses are evaluated here, in time
// and memory proportional to the marker.
#[derive(Debug)]
pub struct Marker {
    // Whether the marker holds when no extra is requested.
    pub applies: bool,
    // The extras that each change `applies` when requested on their own.
    pub flipped_by: BTreeSet<ExtraName>,
}

// Ordered by binding strength, so a new operator first applies the waiting ones that bind at
// least as tightly.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Operator {
    Group,
    Or,
    And,
}

impl Marker {
    pub const ALWAYS: Self = Self::constant(true);

    // Returns `None` for a marker that pep508_rs would reject. Without an environment only the
    // `extra` comparisons are evaluated, which is enough to tell whether the marker parses.
    // Operands and operators wait on explicit stacks, so nesting cannot exhaust the call stack.
    pub fn parse(raw: &str, environment: Option<&MarkerEnvironment>) -> Option<Self> {
        Self::parse_comparisons(raw, environment, false)
    }

    // PEP 751 adds `extras` and `dependency_groups` to the markers of a lock, and pep508_rs knows
    // neither. A lock render cannot tell which extras and groups an install selects, so a
    // comparison with one of them counts as true and only the rest of the marker can rule the
    // package out.
    pub fn parse_lock(raw: &str, environment: &MarkerEnvironment) -> Option<Self> {
        Self::parse_comparisons(raw, Some(environment), true)
    }

    fn parse_comparisons(
        raw: &str,
        environment: Option<&MarkerEnvironment>,
        lock: bool,
    ) -> Option<Self> {
        let mut operands = Vec::new();
        let mut operators = Vec::new();
        let mut rest = raw.trim_start();
        loop {
            while let Some(inner) = rest.strip_prefix('(') {
                operators.push(Operator::Group);
                rest = inner.trim_start();
            }
            let (comparison, tail) = rest.split_at(comparison_end(rest));
            operands.push(if lock && compares_selection(comparison) {
                Some(Self::ALWAYS)
            } else {
                MarkerExpression::from_str(comparison)
                    .ok()?
                    .map(|comparison| Self::comparison(comparison, environment))
            });
            rest = tail;
            while let Some(outer) = rest.strip_prefix(')') {
                loop {
                    match operators.pop()? {
                        Operator::Group => break,
                        operator => apply(&mut operands, operator),
                    }
                }
                rest = outer.trim_start();
            }
            if rest.is_empty() {
                break;
            }
            let (operator, tail) = leading_operator(rest)?;
            while let Some(waiting) = operators.pop_if(|waiting| *waiting >= operator) {
                apply(&mut operands, waiting);
            }
            operators.push(operator);
            rest = tail.trim_start();
        }
        while let Some(operator) = operators.pop() {
            if operator == Operator::Group {
                return None;
            }
            apply(&mut operands, operator);
        }
        // Like pep508_rs, a marker made only of ignored comparisons holds.
        Some(operands.pop().flatten().unwrap_or(Self::ALWAYS))
    }

    const fn constant(applies: bool) -> Self {
        Self {
            applies,
            flipped_by: BTreeSet::new(),
        }
    }

    // The diagram of a single comparison is one node, so pep508_rs still decides what every
    // comparison means.
    fn comparison(comparison: MarkerExpression, environment: Option<&MarkerEnvironment>) -> Self {
        match comparison {
            MarkerExpression::Extra { operator, name } => Self {
                applies: operator == ExtraOperator::NotEqual,
                // pep508_rs never matches a name that is not a valid extra.
                flipped_by: match name {
                    MarkerValueExtra::Extra(name) => BTreeSet::from([name]),
                    MarkerValueExtra::Arbitrary(_) => BTreeSet::new(),
                },
            },
            comparison => Self::constant(environment.is_none_or(|environment| {
                MarkerTree::expression(comparison).evaluate(environment, &[])
            })),
        }
    }

    // `neutral` is the value that leaves the outcome to the other side: true for `and`, false
    // for `or`. Each branch costs no more than the smaller set it moves or the names it drops, so
    // a long chain of extras stays cheap.
    fn combine(mut self, mut other: Self, neutral: bool) -> Self {
        match (self.applies == neutral, other.applies == neutral) {
            // Either side changes the outcome on its own.
            (true, true) => {
                if self.flipped_by.len() < other.flipped_by.len() {
                    std::mem::swap(&mut self, &mut other);
                }
                self.flipped_by.extend(other.flipped_by);
            }
            // Both sides have to change.
            (false, false) => self
                .flipped_by
                .retain(|extra| other.flipped_by.contains(extra)),
            // The deciding side has to change while the neutral one stays.
            (decided_by_other, _) => {
                if decided_by_other {
                    std::mem::swap(&mut self, &mut other);
                }
                for extra in &other.flipped_by {
                    self.flipped_by.remove(extra);
                }
            }
        }
        self
    }
}

// pep508_rs ignores a comparison without meaning, such as `os_name ~= 'posix'`. That one is
// `None` here and leaves the outcome to the other operand.
fn apply(operands: &mut Vec<Option<Marker>>, operator: Operator) {
    let (right, left) = (operands.pop().flatten(), operands.pop().flatten());
    operands.push(match (left, right) {
        (Some(left), Some(right)) => Some(left.combine(right, operator == Operator::And)),
        (left, right) => left.or(right),
    });
}

// Whether a comparison reads `"name" in extras` or `"name" not in dependency_groups`.
fn compares_selection(comparison: &str) -> bool {
    ['"', '\''].into_iter().any(|quote| {
        comparison
            .strip_prefix(quote)
            .and_then(|name| name.split_once(quote))
            .is_some_and(|(_, rest)| {
                matches!(
                    *rest.split_whitespace().collect::<Vec<_>>(),
                    ["in", "extras" | "dependency_groups"]
                        | ["not", "in", "extras" | "dependency_groups"]
                )
            })
    })
}

// A comparison runs up to the next `)`, `and` or `or` outside quotes; pep508_rs validates what
// lies before it.
fn comparison_end(text: &str) -> usize {
    let mut quote = None;
    let mut word_start = true;
    for (index, character) in text.char_indices() {
        if let Some(open) = quote {
            if character == open {
                quote = None;
            }
            continue;
        }
        if character == ')' || (word_start && leading_operator(&text[index..]).is_some()) {
            return index;
        }
        if matches!(character, '"' | '\'') {
            quote = Some(character);
        }
        // A word also starts right after a closing quote, where this still holds.
        word_start = character.is_whitespace() || quote.is_some();
    }
    text.len()
}

// Like pep508_rs, `and` and `or` count only when whitespace or the end of the marker follows.
fn leading_operator(text: &str) -> Option<(Operator, &str)> {
    [("and", Operator::And), ("or", Operator::Or)]
        .into_iter()
        .find_map(|(keyword, operator)| {
            text.strip_prefix(keyword)
                .filter(|rest| !rest.starts_with(|next: char| !next.is_whitespace()))
                .map(|rest| (operator, rest))
        })
}

// Splits a requirement at the `;` that starts its marker. A URL may hold semicolons of its own,
// so like pep508_rs a direct reference ends only at one that follows whitespace.
pub fn split_requirement(raw: &str) -> (&str, Option<&str>) {
    let mut semicolons = raw.match_indices(';').map(|(index, _)| index);
    let separator = if raw.split(';').next().is_some_and(|head| head.contains('@')) {
        semicolons.find(|index| raw[..*index].ends_with(char::is_whitespace))
    } else {
        semicolons.next()
    };
    separator.map_or((raw, None), |index| {
        (&raw[..index], Some(&raw[index + 1..]))
    })
}
