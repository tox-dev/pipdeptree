use std::time::Duration;

use super::super::common::MockProcesses;
use super::{PackageSite, execute, execute_with, render_site, text, write_requiring};
use _pipdeptree::{ProcessError, ProcessOutput};
use rstest::rstest;

#[rstest]
#[case::forward(&["--graph-output", "dot"] as &[&str], "root -> missing [style=dashed]")]
#[case::reverse_depth(
    &["--graph-output", "dot", "--reverse", "--depth", "1"],
    "child -> root"
)]
#[case::forward_depth(
    &["--graph-output", "dot", "--depth", "1"],
    "root -> unique"
)]
#[case::metadata(
    &["--graph-output", "dot", "--metadata", "license"],
    "GPL-3.0 License"
)]
#[case::reverse_metadata(
    &["--graph-output", "dot", "--reverse", "--metadata", "license"],
    "GPL-3.0 License"
)]
fn renders_graphviz_dot(#[case] args: &[&str], #[case] expected: &str) {
    let site = render_site();
    let output = execute(&site, args);

    assert_eq!(
        (
            text(&output).starts_with("digraph {\n"),
            text(&output).contains(expected),
            text(&output).contains("\"graph\" [label="),
            text(&output).ends_with("\n\n"),
        ),
        (true, true, true, true)
    );
}

#[test]
fn limits_graphviz_to_roots_at_depth_zero() {
    let site = render_site();
    let output = execute(&site, &["--graph-output", "dot", "--depth", "0"]);

    assert_eq!(
        (
            text(&output).contains("root [label="),
            text(&output).contains(" -> "),
        ),
        (true, false)
    );
}

#[rstest]
#[case::forward(&[] as &[&str])]
#[case::reverse(&["--reverse"])]
fn keeps_a_cycle_no_root_reaches_at_depth_zero(#[case] args: &[&str]) {
    let site = PackageSite::new();
    write_requiring(&site, "a", &[] as &[&str]);
    write_requiring(&site, "x", &["y"]);
    write_requiring(&site, "y", &["x"]);

    let output = execute(
        &site,
        &[&["--graph-output", "dot", "--depth", "0"], args].concat(),
    );

    assert_eq!(
        text(&output),
        "digraph {\n\ta [label=\"a\\n1\"]\n\tx [label=\"x\\n1\"]\n\ty [label=\"y\\n1\"]\n}\n\n"
    );
}

#[rstest]
#[case::png(
    "png",
    Ok(ProcessOutput { success: true, stdout: b"image".to_vec(), stderr: Vec::new() }),
    0,
    b"image" as &[u8],
    ""
)]
#[case::pdf(
    "pdf",
    Ok(ProcessOutput { success: true, stdout: b"%PDF".to_vec(), stderr: Vec::new() }),
    0,
    b"%PDF" as &[u8],
    ""
)]
#[case::svg(
    "svg",
    Ok(ProcessOutput { success: true, stdout: b"<svg/>".to_vec(), stderr: Vec::new() }),
    0,
    b"<svg/>" as &[u8],
    ""
)]
#[case::failure(
    "png",
    Ok(ProcessOutput { success: false, stdout: Vec::new(), stderr: b"bad format\n".to_vec() }),
    1,
    b"",
    "bad format\n"
)]
#[case::missing(
    "png",
    Err(ProcessError::NotFound),
    1,
    b"",
    "graphviz is not available: command not found\n"
)]
#[case::timed_out(
    "png",
    Err(ProcessError::TimedOut),
    1,
    b"",
    "graphviz did not finish within 300 seconds; use graphviz-dot and run dot on its output\n"
)]
fn pipes_graphviz_formats(
    #[case] format: &str,
    #[case] result: Result<ProcessOutput, ProcessError>,
    #[case] code: i32,
    #[case] expected_stdout: &[u8],
    #[case] expected_stderr: &str,
) {
    let site = render_site();
    let mut processes = MockProcesses::new();
    let graphviz_arg = format!("-T{format}");
    processes
        .expect_run()
        .withf(move |request| {
            request.program == "dot"
                && request.args == [graphviz_arg.as_str()]
                && request.stdin.starts_with(b"digraph {\n")
                && request.timeout == Some(Duration::from_secs(300))
        })
        .return_once(move |_| result);

    let output = execute_with(&processes, &site, &["--graph-output", format], false);

    assert_eq!(
        (
            output.code,
            output.stdout.as_slice(),
            output.stderr.as_str()
        ),
        (code, expected_stdout, expected_stderr)
    );
}

#[test]
fn runs_graphviz_in_an_empty_directory() {
    let site = render_site();
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .withf(|request| {
            request.current_dir.as_deref().is_some_and(|directory| {
                directory.is_absolute()
                    && directory
                        .read_dir()
                        .is_ok_and(|mut entries| entries.next().is_none())
            })
        })
        .return_once(|_| {
            Ok(ProcessOutput {
                success: true,
                stdout: b"#VRML V2.0 utf8\n".to_vec(),
                stderr: Vec::new(),
            })
        });

    let output = execute_with(&processes, &site, &["--graph-output", "vrml"], false);

    assert_eq!(
        (output.code, output.stdout.as_slice()),
        (0, b"#VRML V2.0 utf8\n" as &[u8])
    );
}

#[test]
fn lists_missing_packages_in_reverse_graphs() {
    let site = render_site();

    let mermaid = execute(&site, &["--mermaid", "--reverse"]);
    let dot = execute(&site, &["--graph-output", "dot", "--reverse"]);

    assert_eq!(
        (
            text(&mermaid).contains("missing<br/>(missing)"),
            text(&mermaid).contains("missing -.-> root"),
            text(&dot).contains("(missing)"),
            text(&dot).contains("missing -> root [style=dashed]"),
        ),
        (true, true, true, true)
    );
}

#[test]
fn keeps_parentheses_in_graph_labels() {
    let site = super::PackageSite::new();
    site.write(
        "demo-1.dist-info",
        concat!(
            "Name: demo\n",
            "Version: 1\n",
            "Classifier: License :: OSI Approved :: GNU General Public License v3 (GPLv3+)\n",
        ),
    );

    let mermaid = execute(&site, &["--mermaid", "--metadata", "license"]);
    let dot = execute(&site, &["--graph-output", "dot", "--metadata", "license"]);

    assert_eq!(
        (
            text(&mermaid).contains("GNU General Public License v3 (GPLv3+)\""),
            text(&dot).contains("GNU General Public License v3 (GPLv3+)\""),
        ),
        (true, true)
    );
}

#[test]
fn replaces_nul_in_graphviz_labels() {
    let site = PackageSite::new();
    site.write(
        "hostile-1.dist-info",
        "Name: hostile\nVersion: 1.0\x00\" image=<private.png>] //\n",
    );

    let output = execute(&site, &["--output", "graphviz-dot"]);

    assert!(
        text(&output)
            .contains("hostile [label=\"hostile\\n1.0\u{fffd}\\\" image=<private.png>] //\"]")
    );
}

#[rstest]
#[case::quote_after_backslash("1\\\" color=red] //", "1\\\\\\\" color=red] //")]
#[case::trailing_backslash("1\\", "1\\\\")]
#[case::character_reference("1&#65; &amp;", "1&amp;#65; &amp;amp;")]
fn escapes_graphviz_labels(#[case] version: &str, #[case] escaped: &str) {
    let site = super::PackageSite::new();
    site.write(
        "demo-1.dist-info",
        &format!("Name: demo\nVersion: {version}\n"),
    );

    let dot = execute(&site, &["--graph-output", "dot"]);

    assert!(text(&dot).contains(&format!("demo [label=\"demo\\n{escaped}\"]\n")));
}

#[rstest]
#[case::depth_zero(
    "0",
    concat!(
        "digraph {\n",
        "\tabsent [label=\"absent\\n(missing)\" style=dashed]\n",
        "\tbase [label=\"base\\n1\"]\n",
        "}\n",
    )
)]
#[case::depth_one(
    "1",
    concat!(
        "digraph {\n",
        "\tabsent -> app [style=dashed]\n",
        "\tabsent -> solo [style=dashed]\n",
        "\tabsent [label=\"absent\\n(missing)\" style=dashed]\n",
        "\tapp [label=\"app\\n1\"]\n",
        "\tbase -> mid [label=\"any\"]\n",
        "\tbase -> top [label=\"any\"]\n",
        "\tbase [label=\"base\\n1\"]\n",
        "\tmid [label=\"mid\\n1\"]\n",
        "\tsolo [label=\"solo\\n1\"]\n",
        "\ttop [label=\"top\\n1\"]\n",
        "}\n",
    )
)]
#[case::depth_two(
    "2",
    concat!(
        "digraph {\n",
        "\tabsent -> app [style=dashed]\n",
        "\tabsent -> solo [style=dashed]\n",
        "\tabsent [label=\"absent\\n(missing)\" style=dashed]\n",
        "\tapp [label=\"app\\n1\"]\n",
        "\tbase -> mid [label=\"any\"]\n",
        "\tbase -> top [label=\"any\"]\n",
        "\tbase [label=\"base\\n1\"]\n",
        "\tmid -> app [label=\"any\"]\n",
        "\tmid [label=\"mid\\n1\"]\n",
        "\tpeak [label=\"peak\\n1\"]\n",
        "\tsolo -> top [label=\"any\"]\n",
        "\tsolo [label=\"solo\\n1\"]\n",
        "\ttop -> peak [label=\"any\"]\n",
        "\ttop [label=\"top\\n1\"]\n",
        "}\n",
    )
)]
fn limits_reverse_graphviz_below_missing_roots(#[case] depth: &str, #[case] expected: &str) {
    // In reverse mode the missing absent is a root, so app and solo, which need it, sit one
    // level below it even though app reaches the installed root base only through mid. absent
    // sorts before base, so top must still get its depth from base rather than from solo.
    let site = PackageSite::new();
    write_requiring(&site, "app", &["absent", "mid"]);
    write_requiring(&site, "solo", &["absent"]);
    write_requiring(&site, "mid", &["base"]);
    write_requiring(&site, "base", &[] as &[&str]);
    write_requiring(&site, "top", &["solo", "base"]);
    write_requiring(&site, "peak", &["top"]);
    let output = execute(
        &site,
        &["--graph-output", "dot", "--reverse", "--depth", depth],
    );

    assert_eq!(text(&output), format!("{expected}\n"));
}
