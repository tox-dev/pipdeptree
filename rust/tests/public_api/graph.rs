use rstest::{fixture, rstest};
use serde_json::Value;

use super::common::{PackageSite, execute, execute_in, execute_with_runner, stdout, with_python};

mod extras;
mod filter;
mod version;

#[rstest]
#[case::invalid_syntax("not a requirement !!!")]
#[case::extras("broken_[feature]")]
#[case::specifier("broken_>=1")]
#[case::url("broken_ @ https://example.com/broken.whl")]
#[case::lock_marker("child ; 'feature' in extras")]
fn names_the_distribution_with_an_invalid_requirement(#[case] requirement: &str) {
    let site = PackageSite::new();
    site.write(
        "broken-1.dist-info",
        &format!("Name: broken\nVersion: 1\nRequires-Dist: {requirement}\n"),
    );

    let output = execute(&["--path", site.path().to_str().unwrap()]);

    assert!(
        output.stderr.contains(&format!(
            "Invalid requirement found in broken: {requirement}"
        )),
        "unexpected warning: {}",
        output.stderr
    );
}

#[rstest]
#[case::length_at_limit("child @ x:", "z", 4085, " ; python_version > '1'", true)]
#[case::length_over_limit("child @ x:", "z", 4086, " ; python_version > '1'", false)]
#[case::extras_at_limit("child[a", ",a", 2044, "]", true)]
#[case::extras_over_limit("child[a", ",a", 2045, "]", false)]
#[case::run_at_limit("child @ x:", " ", 32, "y", true)]
#[case::run_over_limit("child @ x:", " ", 33, "y", false)]
#[case::length_over_limit_after_a_semicolon_in_a_url("child @ x:;", "z", 4086, "", false)]
#[case::run_of_tabs_in_a_url_with_a_semicolon("child @ x:;a", "\t", 33, "y", false)]
#[case::run_outside_a_url("child", " ", 33, ">=1", true)]
fn caps_requirement_text_before_parsing(
    #[case] head: &str,
    #[case] filler: &str,
    #[case] count: usize,
    #[case] tail: &str,
    #[case] accepted: bool,
) {
    let requirement = format!("{head}{}{tail}", filler.repeat(count));
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        &format!("Name: root\nVersion: 1\nRequires-Dist: {requirement}\n"),
    );
    site.write("child-1.dist-info", "Name: child\nVersion: 1\n");

    let output = execute(&["--path", site.path().to_str().unwrap(), "-p", "root"]);

    assert_eq!(
        (
            stdout(&output).lines().count(),
            output
                .stderr
                .contains("Invalid requirement found in root: child"),
        ),
        (1 + usize::from(accepted), !accepted)
    );
}

#[test]
fn judges_unique_dependencies_on_the_full_environment() {
    let site = PackageSite::new();
    site.write(
        "foo-1.dist-info",
        "Name: foo\nVersion: 1\nRequires-Dist: shared\n",
    );
    site.write(
        "boto-1.dist-info",
        "Name: boto\nVersion: 1\nRequires-Dist: shared\n",
    );
    site.write("shared-1.dist-info", "Name: shared\nVersion: 1\n");

    let output = execute_in(
        &site,
        &[
            "--packages",
            "foo",
            "--computed",
            "unique-deps-count",
            "--json",
        ],
    );

    assert_eq!(
        (
            output.code,
            stdout(&output).contains("\"unique_deps_count\": 0"),
            stdout(&output).contains("\"unique_deps_count\": 1"),
        ),
        (0, true, false)
    );
}

#[test]
fn follows_unique_dependencies_through_chains_and_cycles() {
    let site = PackageSite::new();
    for (position, (name, requires)) in [
        ("web", "Requires-Dist: api\n"),
        ("api", "Requires-Dist: store\n"),
        ("store", "Requires-Dist: cache\n"),
        ("cache", ""),
        ("left", "Requires-Dist: right\nRequires-Dist: tail\n"),
        ("right", "Requires-Dist: left\nRequires-Dist: tail\n"),
        ("tail", ""),
        ("entry", "Requires-Dist: head\n"),
        ("head", "Requires-Dist: back\n"),
        ("back", "Requires-Dist: head\n"),
    ]
    .into_iter()
    .enumerate()
    {
        site.write(
            &format!("{name}-1.dist-info"),
            &format!("Name: {name}\nVersion: 1\n{requires}"),
        );
        // Each package is twice the size of the one before, so a sum names the packages in it.
        site.write_file(
            format!("{name}-1.dist-info/RECORD"),
            &format!("{name}.bin,,\n"),
        );
        site.write_file(format!("{name}.bin"), &"x".repeat(1 << position));
    }

    let output = execute_in(
        &site,
        &["--computed", "unique-deps-names,unique-deps-size", "--json"],
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let unique = value
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let computed = &entry["package"]["computed"];
            format!(
                "{}: {} {}",
                entry["package"]["key"].as_str().unwrap(),
                computed["unique_deps_names"],
                computed["unique_deps_size"]
            )
        })
        .collect::<Vec<_>>();

    // A package that a cycle through itself keeps installed (head, through back) survives losing
    // its other dependent, while packages that only depend on each other (left, right) go together.
    assert_eq!(
        unique,
        [
            "api: [\"cache\",\"store\"] \"12 B\"",
            "back: [] \"0 B\"",
            "cache: [] \"0 B\"",
            "entry: [] \"0 B\"",
            "head: [\"back\"] \"512 B\"",
            "left: [\"right\",\"tail\"] \"96 B\"",
            "right: [\"left\",\"tail\"] \"80 B\"",
            "store: [\"cache\"] \"8 B\"",
            "tail: [] \"0 B\"",
            "web: [\"api\",\"cache\",\"store\"] \"14 B\"",
        ]
    );
}

// `complete` requests another extra of its own package, as `dataframe` does in dask.
fn self_extra_site(dependents: &[&str]) -> PackageSite {
    let site = PackageSite::new();
    for name in dependents {
        site.write(
            &format!("{name}-1.dist-info"),
            &format!("Name: {name}\nVersion: 1\nRequires-Dist: dask[complete]\n"),
        );
    }
    site.write(
        "dask-1.dist-info",
        concat!(
            "Name: dask\nVersion: 1\n",
            "Requires-Dist: array; extra == 'array'\n",
            "Requires-Dist: dask[array]; extra == 'complete'\n",
        ),
    );
    site.write("array-1.dist-info", "Name: array\nVersion: 1\n");
    site
}

#[rstest]
#[case::one_dependent(&["app"], &["array", "dask"])]
#[case::two_dependents(&["app", "other"], &[])]
fn counts_a_unique_dependency_that_requests_its_own_extra(
    #[case] dependents: &[&str],
    #[case] expected: &[&str],
) {
    let site = self_extra_site(dependents);

    let output = execute_in(&site, &["--computed", "unique-deps-names", "--json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (
            value[0]["package"]["key"].as_str(),
            &value[0]["package"]["computed"]["unique_deps_names"],
        ),
        (Some("app"), &serde_json::json!(expected))
    );
}

#[rstest]
#[case::nothing_requires_it(&[], &["--packages", "dask[complete]"], [2, 1, 1, 1])]
#[case::another_package_requires_it(&["app"], &[], [3, 1, 2, 1])]
fn summarizes_a_package_that_requests_its_own_extra(
    #[case] dependents: &[&str],
    #[case] args: &[&str],
    #[case] expected: [u64; 4],
) {
    let site = self_extra_site(dependents);

    let output = execute_in(&site, &[args, &["--summary", "--output", "json"]].concat());
    let summary: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        [
            "total_packages",
            "direct_dependencies",
            "transitive_dependencies",
            "cyclic_dependencies",
        ]
        .map(|field| summary[field].as_u64().unwrap()),
        expected
    );
}

#[test]
fn reports_cycle_chains() {
    let site = PackageSite::new();
    site.write(
        "aa-1.dist-info",
        "Name: aa\nVersion: 1\nRequires-Dist: bb\n",
    );
    site.write(
        "bb-1.dist-info",
        "Name: bb\nVersion: 1\nRequires-Dist: cc\nRequires-Dist: dd\n",
    );
    site.write(
        "cc-1.dist-info",
        "Name: cc\nVersion: 1\nRequires-Dist: bb\n",
    );
    site.write(
        "dd-1.dist-info",
        "Name: dd\nVersion: 1\nRequires-Dist: aa\n",
    );

    let output = execute(&["--path", site.path().to_str().unwrap()]);

    assert_eq!(
        (
            output.code,
            output
                .stderr
                .contains("Cyclic dependencies found:\n  aa => bb => dd => aa"),
        ),
        (0, true)
    );
}

#[test]
fn keeps_duplicate_requirement_edges() {
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        "Name: root\nVersion: 1\nRequires-Dist: child==0.5\nRequires-Dist: child>=2\n",
    );
    site.write("child-1.dist-info", "Name: child\nVersion: 1\n");

    let output = execute(&["--path", site.path().to_str().unwrap(), "--warn", "fail"]);

    assert_eq!(
        (
            output.code,
            stdout(&output).contains("child [required: ==0.5, installed: 1]"),
            stdout(&output).contains("child [required: >=2, installed: 1]"),
        ),
        (1, true, true)
    );
}

#[test]
fn merges_only_requirements_with_the_same_marker() {
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        concat!(
            "Name: root\nVersion: 1\n",
            "Requires-Dist: child; python_version >= '3'\n",
            "Requires-Dist: child; python_version >= '3'\n",
            "Requires-Dist: child; python_version >= '2'\n",
        ),
    );
    site.write("child-1.dist-info", "Name: child\nVersion: 1\n");

    let output = execute_in(&site, &["--packages", "root"]);

    assert_eq!(
        stdout(&output),
        concat!(
            "root==1\n",
            "├── child [required: Any, installed: 1]\n",
            "└── child [required: Any, installed: 1]\n",
        )
    );
}

#[test]
fn keeps_environment_variable_references_in_direct_urls_literal() {
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        &format!(
            concat!(
                "Name: root\n",
                "Version: 1\n",
                // Cargo sets CARGO_PKG_NAME, so expanding it would merge this edge with the next one.
                "Requires-Dist: child @ https://example.invalid/${{CARGO_PKG_NAME}}\n",
                "Requires-Dist: child @ https://example.invalid/{}\n",
            ),
            env!("CARGO_PKG_NAME")
        ),
    );

    let output = execute_in(&site, &["--packages", "root"]);

    assert_eq!(
        stdout(&output),
        concat!(
            "root==1\n",
            "├── child [required: Any, installed: ?]\n",
            "└── child [required: Any, installed: ?]\n",
        )
    );
}

#[test]
fn keeps_requirement_edges_activated_by_distinct_extras() {
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        concat!(
            "Name: root\n",
            "Version: 1\n",
            "Requires-Dist: child; extra == 'one' or extra == 'two'\n",
            "Provides-Extra: one\n",
            "Provides-Extra: two\n",
        ),
    );
    site.write("child-1.dist-info", "Name: child\nVersion: 1\n");

    let output = execute(&[
        "--path",
        site.path().to_str().unwrap(),
        "--packages",
        "root[one,two]",
        "--warn",
        "silence",
    ]);

    assert_eq!(
        (output.code, stdout(&output)),
        (
            0,
            concat!(
                "root==1\n",
                "├── child [required: Any, installed: 1, extra: one]\n",
                "└── child [required: Any, installed: 1, extra: two]\n",
            ),
        )
    );
}

#[rstest]
#[case::silence("silence", 0, false)]
#[case::suppress("suppress", 0, true)]
#[case::fail("fail", 1, true)]
fn reports_graph_warnings(
    complex_site: PackageSite,
    #[case] warning: &str,
    #[case] code: i32,
    #[case] reported: bool,
) {
    let output = execute(&[
        "--path",
        complex_site.path().to_str().unwrap(),
        "--warn",
        warning,
        "--packages",
        "root",
        "--depth",
        "0",
    ]);

    assert_eq!(
        (
            output.code,
            stdout(&output),
            output.stderr.contains("Invalid requirement found"),
            output.stderr.contains("installed: ?"),
            output.stderr.contains("installed: 1"),
        ),
        (code, "root==1\n", reported, reported, reported)
    );
}

#[rstest]
fn colors_warning_headings(complex_site: PackageSite) {
    let output = with_python(|python| {
        execute_with_runner(
            &_pipdeptree::SystemProcessRunner,
            python,
            &[
                "--path",
                complex_site.path().to_str().unwrap(),
                "--packages",
                "root",
                "--depth",
                "0",
            ],
            true,
        )
    });
    let warning = anstyle::AnsiColor::Yellow.on_default().bold();

    assert_eq!(
        (
            output.code,
            output
                .stderr
                .contains(&format!("{warning}Warning:{warning:#}")),
        ),
        (0, true)
    );
}

#[rstest]
fn reports_cycles_in_summary(complex_site: PackageSite) {
    let output = execute_in(&complex_site, &["--summary", "--output", "json"]);
    let summary: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (
            output.code,
            summary["cyclic_dependencies"].as_u64(),
            summary["missing_dependencies"].as_u64(),
            summary["conflicting_dependencies"]["packages"].as_u64(),
            summary["conflicting_dependencies"]["edges"].as_u64(),
            output.stderr.as_str(),
        ),
        (0, Some(2), Some(1), Some(1), Some(3), "")
    );
}

#[rstest]
fn marks_rich_dependency_status(complex_site: PackageSite) {
    let output = execute_in(
        &complex_site,
        &["--packages", "root", "--output", "rich", "--depth", "1"],
    );

    assert_eq!(
        (
            output.code,
            stdout(&output).contains("⚠ child required: >=2 installed: 1"),
            stdout(&output).contains("✗ missing required: Any installed: ?"),
            stdout(&output).contains("✓ plain required: Any installed: 1"),
            output.stderr.as_str(),
        ),
        (0, true, true, true, "")
    );
}

#[test]
fn renders_cycle_roots() {
    let site = PackageSite::new();
    site.write(
        "cycle-a-1.dist-info",
        "Name: cycle-a\nVersion: 1\nRequires-Dist: cycle-b\n",
    );
    site.write(
        "cycle-b-1.dist-info",
        "Name: cycle-b\nVersion: 1\nRequires-Dist: cycle-a\n",
    );

    let output = execute_in(&site, &["--packages", "cycle-a"]);

    assert_eq!(
        (
            output.code,
            stdout(&output).starts_with("cycle-a==1\n"),
            stdout(&output).contains("cycle-b==1\n"),
            output.stderr.as_str(),
        ),
        (0, true, true, "")
    );
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ActiveExtraGraph {
    Cyclic,
    Convergent,
    Independent,
    EmptySubExtra,
}

#[fixture]
pub(super) fn complex_site() -> PackageSite {
    let site = PackageSite::new();
    site.write(
        "top-1.dist-info",
        "Name: top\nVersion: 1\nRequires-Dist: root[feature]\n",
    );
    site.write(
        "root-1.dist-info",
        concat!(
            "Name: root\n",
            "Version: 1\n",
            "Requires-Dist: child>=2\n",
            "Requires-Dist: child>=3\n",
            "Requires-Dist: plain\n",
            "Requires-Dist: plain\n",
            "Requires-Dist: missing\n",
            "Requires-Dist: nested[leaf]; extra == 'feature'\n",
            "Requires-Dist: absent; extra == 'broken'\n",
            "Requires-Dist: ignored; sys_platform == 'never'\n",
            "Requires-Dist: not a requirement !!!\n",
            "Provides-Extra: feature\n",
            "Provides-Extra: broken\n",
            "Provides-Extra: bad extra\n",
        ),
    );
    site.write("child-1.dist-info", "Name: child\nVersion: 1\n");
    site.write("plain-1.dist-info", "Name: plain\nVersion: 1\n");
    site.write(
        "nested-1.dist-info",
        concat!(
            "Name: nested\n",
            "Version: 1\n",
            "Requires-Dist: leaf; extra == 'leaf'\n",
            "Provides-Extra: leaf\n",
        ),
    );
    site.write("leaf-1.dist-info", "Name: leaf\nVersion: 1\n");
    site.write(
        "cycle-a-1.dist-info",
        "Name: cycle-a\nVersion: 1\nRequires-Dist: cycle-b\n",
    );
    site.write(
        "cycle-b-1.dist-info",
        "Name: cycle-b\nVersion: 1\nRequires-Dist: cycle-a\n",
    );
    site
}

pub(super) fn active_extra_site(graph: ActiveExtraGraph) -> PackageSite {
    let site = PackageSite::new();
    let packages: &[(&str, &str)] = match graph {
        ActiveExtraGraph::Cyclic => &[
            (
                "a-1.dist-info",
                "Name: a\nVersion: 1\nRequires-Dist: b[x]\n",
            ),
            (
                "b-1.dist-info",
                "Name: b\nVersion: 1\nRequires-Dist: c[y]; extra == 'x'\nProvides-Extra: x\n",
            ),
            (
                "c-1.dist-info",
                "Name: c\nVersion: 1\nRequires-Dist: b[x]; extra == 'y'\nProvides-Extra: y\n",
            ),
        ],
        ActiveExtraGraph::Convergent => &[
            (
                "a-1.dist-info",
                concat!(
                    "Name: a\nVersion: 1\n",
                    "Requires-Dist: b[y]; extra == 'x'\n",
                    "Requires-Dist: c[y]; extra == 'x'\n",
                    "Provides-Extra: x\n",
                ),
            ),
            (
                "b-1.dist-info",
                "Name: b\nVersion: 1\nRequires-Dist: a[x]; extra == 'y'\nProvides-Extra: y\n",
            ),
            (
                "c-1.dist-info",
                "Name: c\nVersion: 1\nRequires-Dist: b[y]; extra == 'y'\nProvides-Extra: y\n",
            ),
        ],
        ActiveExtraGraph::Independent => &[
            (
                "alpha-1.dist-info",
                "Name: alpha\nVersion: 1\nRequires-Dist: shared; extra == 'a'\nProvides-Extra: a\n",
            ),
            (
                "beta-1.dist-info",
                "Name: beta\nVersion: 1\nRequires-Dist: shared; extra == 'b'\nProvides-Extra: b\n",
            ),
            ("shared-1.dist-info", "Name: shared\nVersion: 1\n"),
        ],
        ActiveExtraGraph::EmptySubExtra => &[
            (
                "parent-1.dist-info",
                "Name: parent\nVersion: 1\nRequires-Dist: child[empty]; extra == 'feature'\nProvides-Extra: feature\n",
            ),
            (
                "child-1.dist-info",
                "Name: child\nVersion: 1\nProvides-Extra: empty\n",
            ),
        ],
    };
    for (path, metadata) in packages {
        site.write(path, metadata);
    }
    site
}

pub(super) fn scoped_extra_site() -> PackageSite {
    let site = PackageSite::new();
    site.write(
        "selenium-1.dist-info",
        "Name: selenium\nVersion: 1\nRequires-Dist: urllib3[socks]\n",
    );
    site.write(
        "requests-1.dist-info",
        "Name: requests\nVersion: 1\nRequires-Dist: urllib3\n",
    );
    site.write(
        "urllib3-1.dist-info",
        concat!(
            "Name: urllib3\n",
            "Version: 1\n",
            "Requires-Dist: pysocks; extra == 'socks'\n",
            "Provides-Extra: socks\n",
        ),
    );
    site.write("pysocks-1.dist-info", "Name: pysocks\nVersion: 1\n");
    site
}

pub(super) fn branch_contains(value: &Value, root: &str, parent: &str, child: &str) -> bool {
    value
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["package_name"] == root)
        .unwrap()["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["package_name"] == parent)
        .unwrap()["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["package_name"] == child)
}

pub(super) fn visible_names(output: &_pipdeptree::Execution) -> Vec<String> {
    serde_json::from_slice::<Vec<Value>>(&output.stdout)
        .unwrap()
        .iter()
        .map(|value| {
            value["package"]["package_name"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect()
}

pub(super) fn extra_chain_site() -> PackageSite {
    let site = PackageSite::new();
    for parent in ["top-a", "top-z"] {
        site.write(
            &format!("{parent}-1.dist-info"),
            &format!("Name: {parent}\nVersion: 1\nRequires-Dist: root[feature]\n"),
        );
    }
    site.write(
        "root-1.dist-info",
        concat!(
            "Name: root\n",
            "Version: 1\n",
            "Requires-Dist: nested[leaf]; extra == 'feature'\n",
            "Requires-Dist: missing; extra == 'feature'\n",
            "Provides-Extra: feature\n",
        ),
    );
    site.write(
        "nested-1.dist-info",
        concat!(
            "Name: nested\n",
            "Version: 1\n",
            "Requires-Dist: leaf[next]; extra == 'leaf'\n",
            "Provides-Extra: leaf\n",
        ),
    );
    site.write(
        "leaf-1.dist-info",
        concat!(
            "Name: leaf\n",
            "Version: 1\n",
            "Requires-Dist: final; extra == 'next'\n",
            "Provides-Extra: next\n",
        ),
    );
    site.write("final-1.dist-info", "Name: final\nVersion: 1\n");
    site
}

pub(super) fn collect_tree_names(value: &Value, names: &mut Vec<String>) {
    if let Some(package) = value.get("package_name").and_then(Value::as_str) {
        names.push(package.to_string());
    }
    for dependency in value
        .get("dependencies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect_tree_names(dependency, names);
    }
    if let Some(roots) = value.as_array() {
        for root in roots {
            collect_tree_names(root, names);
        }
    }
}
