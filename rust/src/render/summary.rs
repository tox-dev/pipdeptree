use std::collections::{BTreeMap, HashSet};
use std::str::FromStr;

use anstyle::Style;
use pep508_rs::pep440_rs::{Version, VersionSpecifiers};
use serde_json::json;
use textwrap::core::display_width;

use crate::graph::Graph;
use crate::options::{Format, Options};

use super::shared::format_size;
use super::text::is_unicode;

pub(super) fn render(
    graph: &Graph,
    options: &Options,
    color: bool,
    terminal_width: Option<usize>,
) -> String {
    let summary = Summary::new(graph, options.resolved());
    if options.output_format == Format::Json {
        return summary.json();
    }
    let rows = summary.rows();
    if options.output_format == Format::Rich {
        return rich_table(
            "environment summary",
            &rows,
            color,
            is_unicode(&options.encoding),
            terminal_width,
        );
    }
    text_rows(&rows)
}

fn text_rows(rows: &[(String, String)]) -> String {
    let width = rows.iter().map(|(label, _)| label.len()).max().unwrap_or(0);
    rows.iter()
        .map(|(label, value)| format!("{:<width$} {value}", format!("{label}:"), width = width + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Summary {
    total: usize,
    direct: usize,
    max_depth: usize,
    cycles: usize,
    installed: Option<InstalledSummary>,
}

struct InstalledSummary {
    missing: usize,
    conflicting_packages: usize,
    conflicting_edges: usize,
    licenses: BTreeMap<String, usize>,
    min_requires_python: String,
    total_size: u64,
}

impl Summary {
    fn new(graph: &Graph, resolved: bool) -> Self {
        let total = graph.visible_indices().count();
        let direct = direct_dependencies(graph);
        let installed = (!resolved).then(|| {
            let (conflicting_packages, conflicting_edges) = graph.conflicts();
            InstalledSummary {
                missing: graph.missing_dependencies(),
                conflicting_packages,
                conflicting_edges,
                licenses: license_breakdown(graph),
                min_requires_python: min_requires_python(graph),
                total_size: graph
                    .visible_indices()
                    .map(|index| graph.nodes[index].package.size())
                    .sum(),
            }
        });
        Self {
            total,
            direct,
            max_depth: max_depth(graph),
            cycles: graph.cycle_count(),
            installed,
        }
    }

    fn rows(&self) -> Vec<(String, String)> {
        let mut rows = vec![
            ("total packages".to_string(), self.total.to_string()),
            ("direct dependencies".to_string(), self.direct.to_string()),
            (
                "transitive dependencies".to_string(),
                (self.total - self.direct).to_string(),
            ),
            ("max depth".to_string(), self.max_depth.to_string()),
            ("cyclic dependencies".to_string(), self.cycles.to_string()),
        ];
        let Some(installed) = &self.installed else {
            let note = "n/a (resolved from index/lock - package metadata unavailable)".to_string();
            rows.extend(
                [
                    "missing dependencies",
                    "conflicting dependencies",
                    "licenses",
                ]
                .map(|label| (label.to_string(), note.clone())),
            );
            return rows;
        };
        rows.extend([
            (
                "missing dependencies".to_string(),
                installed.missing.to_string(),
            ),
            (
                "conflicting dependencies".to_string(),
                format!(
                    "{} ({} edges)",
                    installed.conflicting_packages, installed.conflicting_edges
                ),
            ),
            ("licenses".to_string(), license_text(&installed.licenses)),
            (
                "unknown licenses".to_string(),
                installed
                    .licenses
                    .get("(N/A)")
                    .copied()
                    .unwrap_or(0)
                    .to_string(),
            ),
            (
                "copyleft licenses".to_string(),
                if has_copyleft(&installed.licenses) {
                    "yes"
                } else {
                    "no"
                }
                .to_string(),
            ),
            (
                "min requires-python".to_string(),
                installed.min_requires_python.clone(),
            ),
            ("total size".to_string(), format_size(installed.total_size)),
        ]);
        rows
    }

    fn json(&self) -> String {
        let mut value = json!({
            "total_packages": self.total,
            "direct_dependencies": self.direct,
            "transitive_dependencies": self.total - self.direct,
            "max_depth": self.max_depth,
            "cyclic_dependencies": self.cycles,
        });
        if let Some(installed) = &self.installed {
            value["missing_dependencies"] = json!(installed.missing);
            value["conflicting_dependencies"] = json!({
                "packages": installed.conflicting_packages,
                "edges": installed.conflicting_edges,
            });
            value["licenses"] = json!({
                "breakdown": installed.licenses,
                "unknown": installed.licenses.get("(N/A)").copied().unwrap_or(0),
                "copyleft": has_copyleft(&installed.licenses),
            });
            value["min_requires_python"] = json!(installed.min_requires_python);
            value["total_size"] = json!(format_size(installed.total_size));
            value["total_size_raw"] = json!(installed.total_size);
        }
        serde_json::to_string_pretty(&value).expect("serializing summary cannot fail")
    }
}

fn rich_table(
    title: &str,
    rows: &[(String, String)],
    color: bool,
    unicode: bool,
    terminal_width: Option<usize>,
) -> String {
    let first = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0);
    let mut second = rows
        .iter()
        .map(|(_, value)| display_width(value))
        .max()
        .unwrap_or(0);
    if let Some(width) = terminal_width {
        if width < first + 9 {
            return text_rows(rows);
        }
        second = second.min(width - first - 7);
    }
    let first_bar = if unicode { "━" } else { "-" }.repeat(first + 2);
    let second_bar = if unicode { "━" } else { "-" }.repeat(second + 2);
    let (top, vertical, bottom) = if unicode {
        (
            format!("┏{first_bar}┳{second_bar}┓"),
            "┃",
            format!("┗{first_bar}┻{second_bar}┛"),
        )
    } else {
        (
            format!("+{first_bar}+{second_bar}+"),
            "|",
            format!("+{first_bar}+{second_bar}+"),
        )
    };
    // Off a terminal a long license widens the table without bound, and format! panics on a
    // width above u16::MAX, so the title is padded by hand.
    let margin = (first + second + 7).saturating_sub(display_width(title));
    let title = format!(
        "{}{title}{}",
        " ".repeat(margin / 2),
        " ".repeat(margin - margin / 2)
    );
    let mut lines = vec![title, top];
    for (label, value) in rows {
        for (index, value) in textwrap::wrap(value, second).iter().enumerate() {
            let label = if index == 0 { label.as_str() } else { "" };
            let label = if color {
                let style = Style::new().bold();
                format!("{style}{label:<first$}{style:#}")
            } else {
                format!("{label:<first$}")
            };
            lines.push(format!(
                "{vertical} {label} {vertical} {value}{} {vertical}",
                " ".repeat(second - display_width(value))
            ));
        }
    }
    lines.push(bottom);
    lines.join("\n")
}

// The longest simple path through a cycle takes time exponential in the cycle's size to find,
// so a cycle counts as all of its members. The condensed graph is acyclic, so one pass from the
// dependencies up measures it. `components` lists dependents first, and an edge inside a
// component reads a depth of zero.
fn max_depth(graph: &Graph) -> usize {
    let mut depth = vec![0; graph.nodes.len()];
    for component in graph.components().iter().rev() {
        let below = component
            .iter()
            .flat_map(|node| graph.expanded_children(*node))
            .filter_map(|dependency| dependency.target)
            .map(|child| depth[child])
            .max()
            .unwrap_or(0);
        for node in component {
            depth[*node] = below + component.len();
        }
    }
    graph
        .roots(false, false)
        .into_iter()
        .map(|root| depth[root])
        .max()
        .unwrap_or(0)
}

fn direct_dependencies(graph: &Graph) -> usize {
    let transitive = graph
        .visible_indices()
        .flat_map(|index| graph.expanded_children(index))
        .filter_map(|dependency| dependency.target)
        .collect::<HashSet<_>>()
        .len();
    graph.visible_indices().count() - transitive
}

fn license_breakdown(graph: &Graph) -> BTreeMap<String, usize> {
    let mut result = BTreeMap::new();
    for index in graph.visible_indices() {
        *result
            .entry(graph.nodes[index].package.license())
            .or_default() += 1;
    }
    result
}

fn license_text(licenses: &BTreeMap<String, usize>) -> String {
    if licenses.is_empty() {
        return "none".to_string();
    }
    licenses
        .iter()
        .map(|(license, count)| {
            if spells_entries(license) {
                format!("{}: {count}", json!(license))
            } else {
                format!("{license}: {count}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// Entries read `(license): count` joined by `, `; license text that spells either separator would
// read as extra entries, so it prints as its JSON summary key instead. Look-alike letters such as
// Lisu tone marks pass any character-class test, so text whose own parentheses do not pair up is
// suspect too, as is whitespace other than a plain space, which can fake a line break. Full-width
// and other look-alike marks can spell separators without ASCII ones, and std has no Unicode
// punctuation category, so non-ASCII text counts as suspect once it holds a comma, a colon or any
// visible non-ASCII mark.
fn spells_entries(license: &str) -> bool {
    license.contains(", (")
        || license
            .find(')')
            .is_some_and(|end| license[end..].contains(':'))
        || license[1..license.len() - 1]
            .chars()
            .try_fold(0_usize, |depth, char| match char {
                '(' => Some(depth + 1),
                ')' => depth.checked_sub(1),
                _ => Some(depth),
            })
            != Some(0)
        || license
            .chars()
            .any(|char| char.is_whitespace() && char != ' ')
        || (!license.is_ascii()
            && license.chars().any(|char| {
                matches!(char, ',' | ':')
                    || !(char.is_ascii()
                        || char.is_alphanumeric()
                        || display_width(char.encode_utf8(&mut [0; 4])) == 0)
            }))
}

fn has_copyleft(licenses: &BTreeMap<String, usize>) -> bool {
    licenses.keys().any(|license| {
        ["AGPL", "LGPL", "GPL", "MPL", "EUPL", "CDDL"]
            .iter()
            .any(|marker| license.to_ascii_uppercase().contains(marker))
    })
}

fn min_requires_python(graph: &Graph) -> String {
    let mut versions = Vec::new();
    for raw in graph
        .visible_indices()
        .filter_map(|index| graph.nodes[index].package.requires_python())
    {
        if VersionSpecifiers::from_str(raw).is_err() {
            continue;
        }
        for specifier in raw.split(',').map(str::trim) {
            if let Some(version) = specifier
                .strip_prefix(">=")
                .or_else(|| specifier.strip_prefix('>'))
                .or_else(|| specifier.strip_prefix("=="))
                && let Ok(version) = Version::from_str(version.trim())
            {
                versions.push(version);
            }
        }
    }
    versions
        .into_iter()
        .max()
        .map_or_else(|| "n/a".to_string(), |version| version.to_string())
}
