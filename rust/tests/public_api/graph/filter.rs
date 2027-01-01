use super::super::common::{PackageSite, execute, execute_in, stdout};
use super::{collect_tree_names, complex_site, self_extra_site, visible_names};
use rstest::rstest;
use serde_json::Value;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

#[test]
fn selects_missing_requirements_in_reverse_filters() {
    let site = PackageSite::new();
    site.write(
        "holder-1.dist-info",
        "Name: holder\nVersion: 1\nRequires-Dist: ghost\n",
    );
    site.write("other-1.dist-info", "Name: other\nVersion: 1\n");

    let output = execute_in(&site, &["--reverse", "--packages", "ghost"]);

    assert_eq!(
        (
            output.code,
            stdout(&output).contains("ghost==?"),
            stdout(&output).contains("holder==1"),
            stdout(&output).contains("other"),
        ),
        (0, true, true, false)
    );
}

#[rstest]
#[case::include(&["--reverse", "--packages", "real"], "real==1\n└── holder==1 [requires: real]\n")]
#[case::exclude(&["--reverse", "--exclude", "ghost"], "real==1\n└── holder==1 [requires: real]\n")]
#[case::graphviz(
    &["--reverse", "--packages", "real", "-o", "graphviz-dot"],
    "digraph {\n\tholder [label=\"holder\\n1\"]\n\treal -> holder [label=\"any\"]\n\treal [label=\"real\\n1\"]\n}\n\n"
)]
fn hides_unselected_missing_requirements_in_reverse_filters(
    #[case] args: &[&str],
    #[case] expected: &str,
) {
    let site = PackageSite::new();
    site.write(
        "holder-1.dist-info",
        "Name: holder\nVersion: 1\nRequires-Dist: ghost\nRequires-Dist: real\n",
    );
    site.write("real-1.dist-info", "Name: real\nVersion: 1\n");

    let output = execute_in(&site, args);

    assert_eq!((output.code, stdout(&output)), (0, expected));
}

#[test]
fn keeps_shared_dependencies_of_excluded_packages() {
    let site = PackageSite::new();
    site.write(
        "doomed-1.dist-info",
        "Name: doomed\nVersion: 1\nRequires-Dist: shared\nRequires-Dist: lonely\n",
    );
    site.write(
        "keeper-1.dist-info",
        "Name: keeper\nVersion: 1\nRequires-Dist: shared\n",
    );
    site.write("shared-1.dist-info", "Name: shared\nVersion: 1\n");
    site.write("lonely-1.dist-info", "Name: lonely\nVersion: 1\n");

    let output = execute_in(
        &site,
        &["--exclude", "doomed", "--exclude-dependencies", "--json"],
    );

    assert_eq!(
        (output.code, visible_names(&output), output.stderr.as_str()),
        (0, vec!["keeper".to_string(), "shared".to_string()], "")
    );
}

#[rstest]
#[case::nothing_else(&["app"], &[])]
#[case::another_package(&["app", "other"], &["array", "dask", "other"])]
fn excludes_a_dependency_that_requests_its_own_extra(
    #[case] dependents: &[&str],
    #[case] expected: &[&str],
) {
    let site = self_extra_site(dependents);

    let output = execute_in(
        &site,
        &["--exclude", "app", "--exclude-dependencies", "--json"],
    );
    let expected = expected.iter().map(ToString::to_string).collect::<Vec<_>>();

    assert_eq!(
        (output.code, visible_names(&output), output.stderr.as_str()),
        (0, expected, "")
    );
}

// Rescanning a dependency's holders on every edge that reaches it was quadratic in the requirements
// one package has on it; zkeep holds it too, so no scan could stop early.
#[test]
fn excludes_dependencies_in_time_linear_in_requirements() {
    let requires = (0..150_000).fold(String::new(), |mut lines, number| {
        let _ = writeln!(lines, "Requires-Dist: shared!={number}.5");
        lines
    });
    let site = PackageSite::new();
    site.write(
        "doomed-1.dist-info",
        &format!("Name: doomed\nVersion: 1\n{requires}"),
    );
    site.write("shared-1.dist-info", "Name: shared\nVersion: 1\n");
    site.write(
        "zkeep-1.dist-info",
        "Name: zkeep\nVersion: 1\nRequires-Dist: shared\n",
    );

    let start = Instant::now();
    let output = execute_in(&site, &["--exclude", "doomed", "--exclude-dependencies"]);
    let elapsed = start.elapsed();

    assert_eq!(
        (stdout(&output), elapsed < Duration::from_secs(10)),
        ("zkeep==1\n└── shared [required: Any, installed: 1]\n", true),
        "took {elapsed:?}"
    );
}

#[rstest]
#[case::forward(&["--exclude", "doomed"], &["core", "plugin"])]
#[case::reverse(
    &["--exclude", "lonely", "--reverse"],
    &["core", "doomed", "plugin", "repeated"]
)]
fn counts_repeated_requirements_of_excluded_packages(
    #[case] args: &[&str],
    #[case] expected: &[&str],
) {
    let site = PackageSite::new();
    site.write(
        "doomed-1.dist-info",
        "Name: doomed\nVersion: 1\nRequires-Dist: repeated\n",
    );
    site.write(
        "repeated-1.dist-info",
        concat!(
            "Name: repeated\n",
            "Version: 1\n",
            "Requires-Dist: core\n",
            "Requires-Dist: core<2\n",
            "Requires-Dist: lonely\n",
            "Requires-Dist: lonely<2\n",
        ),
    );
    site.write(
        "core-1.dist-info",
        "Name: core\nVersion: 1\nRequires-Dist: plugin\n",
    );
    site.write(
        "plugin-1.dist-info",
        "Name: plugin\nVersion: 1\nRequires-Dist: core\n",
    );
    site.write("lonely-1.dist-info", "Name: lonely\nVersion: 1\n");

    let output = execute_in(
        &site,
        &[args, &["--exclude-dependencies", "--json"]].concat(),
    );
    let expected = expected.iter().map(ToString::to_string).collect::<Vec<_>>();

    assert_eq!(
        (output.code, visible_names(&output), output.stderr.as_str()),
        (0, expected, "")
    );
}

#[test]
fn keeps_separator_boundaries_in_patterns() {
    let site = PackageSite::new();
    site.write("pytest-1.dist-info", "Name: pytest\nVersion: 1\n");
    site.write("py-demo-1.dist-info", "Name: py.demo\nVersion: 1\n");

    let output = execute_in(&site, &["--packages", "py.*", "--exclude", "x_", "--json"]);

    assert_eq!(
        (output.code, visible_names(&output), output.stderr.as_str()),
        (0, vec!["py.demo".to_string()], "")
    );
}

#[rstest]
#[case::exclude(&["--exclude", "root", "--json"], &["child", "cycle-a", "cycle-b", "leaf", "nested", "plain", "top"])]
#[case::exclude_dependencies(
    &["--exclude", "root", "--exclude-dependencies", "--json"],
    &["cycle-a", "cycle-b", "top"]
)]
#[case::include(
    &["--packages", "root", "--json"],
    &["child", "leaf", "nested", "plain", "root"]
)]
#[case::reverse(
    &["--packages", "child", "--reverse", "--json"],
    &["child", "root", "top"]
)]
#[case::reverse_exclude(
    &["--exclude", "root", "--exclude-dependencies", "--reverse", "--json"],
    &["child", "cycle-a", "cycle-b", "leaf", "nested", "plain"]
)]
fn filters_packages(complex_site: PackageSite, #[case] args: &[&str], #[case] expected: &[&str]) {
    let output = execute_in(&complex_site, args);
    let expected = expected.iter().map(ToString::to_string).collect::<Vec<_>>();

    assert_eq!(
        (output.code, visible_names(&output), output.stderr.as_str()),
        (0, expected, "")
    );
}

#[rstest]
fn allows_wildcard_include_with_specific_exclude(complex_site: PackageSite) {
    let output = execute_in(
        &complex_site,
        &["--packages", "*", "--exclude", "root", "--json"],
    );

    assert_eq!(
        (
            output.code,
            visible_names(&output).contains(&"root".to_string()),
            output.stderr.as_str(),
        ),
        (0, false, "")
    );
}

#[rstest]
fn omits_hidden_reverse_parents(complex_site: PackageSite) {
    let output = execute_in(
        &complex_site,
        &[
            "--packages",
            "child",
            "--exclude",
            "root",
            "--reverse",
            "--json-tree",
        ],
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut names = Vec::new();
    collect_tree_names(&value, &mut names);
    names.sort_unstable();

    assert_eq!(
        (output.code, names, output.stderr.as_str()),
        (0, vec!["child".to_string(), "top".to_string()], "")
    );
}

#[rstest]
fn rejects_literal_filter_overlap(complex_site: PackageSite) {
    let output = execute_in(&complex_site, &["--packages", "root", "--exclude", "root"]);

    assert_eq!(
        (
            output.code,
            output.stdout.is_empty(),
            output.stderr.contains("--packages and --exclude"),
        ),
        (1, true, true)
    );
}

#[rstest]
#[case::missing("absent", "suppress", 0, true)]
#[case::partial("root,absent", "suppress", 0, true)]
#[case::invalid_glob("a**b", "suppress", 0, true)]
#[case::silence("absent", "silence", 0, false)]
#[case::fail("absent", "fail", 1, true)]
fn reports_unmatched_filters(
    complex_site: PackageSite,
    #[case] packages: &str,
    #[case] warning: &str,
    #[case] code: i32,
    #[case] reported: bool,
) {
    let output = execute(&[
        "--path",
        complex_site.path().to_str().unwrap(),
        "--packages",
        packages,
        "--warn",
        warning,
    ]);

    assert_eq!(
        (
            output.code,
            output.stdout.is_empty(),
            output.stderr.contains("No packages matched"),
        ),
        (code, true, reported)
    );
}

#[rstest]
#[case::suppress(
    "suppress",
    0,
    "No packages matched using the following patterns: absent\n"
)]
#[case::silence("silence", 0, "")]
#[case::fail(
    "fail",
    1,
    "No packages matched using the following patterns: absent\n"
)]
fn reports_unmatched_filters_for_non_text_output(
    complex_site: PackageSite,
    #[values("json", "json-tree", "cyclonedx-json", "mermaid", "graphviz-dot")] format: &str,
    #[case] warning: &str,
    #[case] code: i32,
    #[case] stderr: &str,
) {
    let output = execute(&[
        "--path",
        complex_site.path().to_str().unwrap(),
        "--packages",
        "root,absent",
        "--output",
        format,
        "--warn",
        warning,
    ]);

    assert_eq!(
        (
            output.code,
            output.stdout.is_empty(),
            output.stderr.as_str()
        ),
        (code, true, stderr)
    );
}

#[rstest]
#[case::json(&["--json"])]
#[case::json_tree(&["--json-tree"])]
#[case::mermaid(&["--mermaid"])]
#[case::graphviz(&["--graph-output", "dot"])]
fn silences_warnings_for_non_text_output(complex_site: PackageSite, #[case] format: &[&str]) {
    let output = execute(
        &[
            "--path",
            complex_site.path().to_str().unwrap(),
            "--warn",
            "fail",
            "--packages",
            "root",
        ]
        .into_iter()
        .chain(format.iter().copied())
        .collect::<Vec<_>>(),
    );

    assert_eq!(
        (
            output.code,
            output.stdout.is_empty(),
            output.stderr.as_str()
        ),
        (0, false, "")
    );
}

#[test]
fn filters_diamond_dependencies_once() {
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        "Name: root\nVersion: 1\nRequires-Dist: left\nRequires-Dist: right\n",
    );
    site.write(
        "left-1.dist-info",
        "Name: left\nVersion: 1\nRequires-Dist: leaf\n",
    );
    site.write(
        "right-1.dist-info",
        "Name: right\nVersion: 1\nRequires-Dist: leaf\n",
    );
    site.write("leaf-1.dist-info", "Name: leaf\nVersion: 1\n");

    let output = execute_in(&site, &["--packages", "root", "--json"]);

    assert_eq!(
        (output.code, visible_names(&output), output.stderr.as_str()),
        (
            0,
            ["leaf", "left", "right", "root"]
                .map(str::to_string)
                .to_vec(),
            "",
        )
    );
}
