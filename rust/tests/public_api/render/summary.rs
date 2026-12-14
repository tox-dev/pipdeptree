use std::collections::BTreeSet;

use rstest::{fixture, rstest};
use serde_json::Value;
use textwrap::core::display_width;

use super::{PackageSite, execute, lock_file, path, render_site, text};

#[test]
fn renders_installed_summary_metrics() {
    let site = render_site();
    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (
            value["total_packages"].as_u64(),
            value["direct_dependencies"].as_u64(),
            value["transitive_dependencies"].as_u64(),
            value["max_depth"].as_u64(),
            value["missing_dependencies"].as_u64(),
            value["conflicting_dependencies"]["packages"].as_u64(),
            value["conflicting_dependencies"]["edges"].as_u64(),
            value["licenses"]["copyleft"].as_bool(),
            value["min_requires_python"].as_str(),
            value["total_size_raw"].as_u64(),
        ),
        (
            Some(6),
            Some(3),
            Some(3),
            Some(3),
            Some(1),
            Some(1),
            Some(2),
            Some(true),
            Some("3.11"),
            Some(0),
        )
    );
}

#[rstest]
#[case::plain(&["--summary"] as &[&str], false, "total packages:")]
#[case::rich(&["--summary", "--output", "rich"], false, "environment summary")]
#[case::rich_color(&["--summary", "--output", "rich"], true, "\u{1b}[")]
fn renders_summary_tables(#[case] args: &[&str], #[case] color: bool, #[case] expected: &str) {
    let site = render_site();
    let output = super::execute_with(&_pipdeptree::SystemProcessRunner, &site, args, color);

    assert!(text(&output).contains(expected));
}

#[rstest]
#[case::unicode(60, "utf-8", false)]
#[case::ascii(60, "ascii", false)]
#[case::color(60, "utf-8", true)]
#[case::minimum(33, "utf-8", false)]
fn fits_summary_to_terminal_width(
    licensed_site: PackageSite,
    #[case] width: usize,
    #[case] encoding: &str,
    #[case] color: bool,
) {
    let output = execute_at_width(&licensed_site, width, encoding, color);

    assert_eq!(
        text(&output)
            .lines()
            .map(display_width)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([width])
    );
}

#[rstest]
#[case::words("MIT OR Apache-2.0 OR BSD-3-Clause", "")]
#[case::long_word("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ", "")]
#[case::wide_characters("许可证许可证许可证许可证许可证许可证", "\"")]
#[case::combining_characters("Cafe\u{301} Cafe\u{301} Cafe\u{301} Cafe\u{301} Cafe\u{301}", "\"")]
fn preserves_wrapped_summary_licenses(
    #[case] license: &str,
    #[case] quote: &str,
    #[with(license)] licensed_site: PackageSite,
) {
    let output = execute_at_width(&licensed_site, 40, "utf-8", false);
    let values = text(&output)
        .lines()
        .skip_while(|line| !line.contains("licenses"))
        .take_while(|line| !line.contains("unknown licenses"))
        .map(|line| line.split('┃').nth(2).unwrap().trim())
        .collect::<String>();

    assert_eq!(
        values.replace(' ', ""),
        format!("{quote}({license}){quote}:1").replace(' ', "")
    );
}

#[rstest]
fn centers_the_summary_title_over_a_table_wider_than_any_format_width(
    #[with(&"A".repeat(usize::from(u16::MAX)))] licensed_site: PackageSite,
) {
    let output = execute(&licensed_site, &["--summary", "--output", "rich"]);
    let lines = text(&output).lines().collect::<Vec<_>>();

    assert_eq!(
        (
            output.code,
            lines[0].trim(),
            display_width(lines[0]),
            lines.iter().filter(|line| line.contains("AAAA")).count(),
        ),
        (0, "environment summary", display_width(lines[1]), 1)
    );
}

#[rstest]
fn renders_summary_licenses_with_unterminated_escapes(
    #[with(&format!("\x1b] {}", "\x1b[0000000000 ".repeat(40)))] licensed_site: PackageSite,
) {
    let output = execute_at_width(&licensed_site, 200, "utf-8", false);

    assert_eq!(
        (
            output.code,
            text(&output).contains("(\u{fffd}] \u{fffd}[0000000000")
        ),
        (0, true)
    );
}

#[rstest]
#[case::counts(
    "AGPL-3.0-only): 12, (Apache-2.0): 30, (MIT",
    r#""(AGPL-3.0-only): 12, (Apache-2.0): 30, (MIT)": 1"#
)]
#[case::spaced_colon("GPL-3.0-only) : 12, (MIT", r#""(GPL-3.0-only) : 12, (MIT)": 1"#)]
#[case::entry_start("MIT: 12, (Apache-2.0", r#""(MIT: 12, (Apache-2.0)": 1"#)]
#[case::quotes(r#"MIT"): 2, ("GPL"#, r#""(MIT\"): 2, (\"GPL)": 1"#)]
#[case::backslash(r"MIT\): 2, (GPL", r#""(MIT\\): 2, (GPL)": 1"#)]
#[case::nested_parentheses(
    "MIT OR (Apache-2.0 AND BSD-3-Clause)",
    "(MIT OR (Apache-2.0 AND BSD-3-Clause)): 1"
)]
#[case::inner_parentheses("GPL v3 (GPLv3+)", "(GPL v3 (GPLv3+)): 1")]
#[case::colon_before_parenthesis("LicenseRef-see: LICENSE", "(LicenseRef-see: LICENSE): 1")]
#[case::full_width_parentheses(
    "MIT\u{ff09}: 5, \u{ff08}GPL",
    "\"(MIT\u{ff09}: 5, \u{ff08}GPL)\": 1"
)]
#[case::full_width_colon("MIT)\u{ff1a} 5, \u{ff08}GPL", "\"(MIT)\u{ff1a} 5, \u{ff08}GPL)\": 1")]
#[case::full_width_marks_only(
    "MIT\u{ff09}\u{ff1a} 5\u{ff0c} \u{ff08}GPL",
    "\"(MIT\u{ff09}\u{ff1a} 5\u{ff0c} \u{ff08}GPL)\": 1"
)]
#[case::entry_start_only("MIT, (Apache-2.0)", r#""(MIT, (Apache-2.0))": 1"#)]
#[case::colon_after_parenthesis_only(
    "MIT (see LICENSE): https://example.org",
    r#""(MIT (see LICENSE): https://example.org)": 1"#
)]
#[case::unclosed_parenthesis("MIT (GPL", r#""(MIT (GPL)": 1"#)]
#[case::unopened_parenthesis("MIT) GPL", r#""(MIT) GPL)": 1"#)]
#[case::lisu_marks("MIT)\u{a4fd} 5\u{a4f9} (GPL", "\"(MIT)\u{a4fd} 5\u{a4f9} (GPL)\": 1")]
#[case::line_separator(
    "MIT\u{2028}copyleft licenses\u{a4fd} no",
    "\"(MIT\u{2028}copyleft licenses\u{a4fd} no)\": 1"
)]
#[case::ideographic_space("MIT\u{3000}GPL", "\"(MIT\u{3000}GPL)\": 1")]
#[case::non_ascii_comma("Café, MIT", r#""(Café, MIT)": 1"#)]
#[case::balanced_version("Apache (2.0)", "(Apache (2.0)): 1")]
#[case::non_ascii_name("Café License 2.0", r#""(Café License 2.0)": 1"#)]
#[case::combining_mark("Cafe\u{301} License", "\"(Cafe\u{301} License)\": 1")]
#[case::syllabic_parentheses(
    "MIT\u{1450}\u{a4fd} 5\u{a4f9} \u{1455}GPL",
    "\"(MIT\u{1450}\u{a4fd} 5\u{a4f9} \u{1455}GPL)\": 1"
)]
#[case::tab("MIT\tGPL", r#""(MIT\tGPL)": 1"#)]
fn keeps_summary_license_text_in_one_entry(
    #[case] license: &str,
    #[case] expected: &str,
    #[values(&["--summary"] as &[&str], &["--summary", "--output", "rich"])] args: &[&str],
) {
    let output = execute(&licensed_site(license), args);

    assert_eq!(
        text(&output).lines().find_map(|line| {
            line.trim_start_matches(['\u{2503}', ' '])
                .strip_prefix("licenses")
                .map(|row| row.trim_matches([':', ' ', '\u{2503}']))
        }),
        Some(expected)
    );
}

#[rstest]
fn aligns_unicode_summary_borders(
    #[with("许可证许可证许可证许可证许可证")] licensed_site: PackageSite,
) {
    let output = execute_at_width(&licensed_site, 40, "utf-8", false);

    assert_eq!(
        text(&output)
            .lines()
            .map(display_width)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([40])
    );
}

#[rstest]
#[case::zero(0)]
#[case::narrow(20)]
#[case::below_minimum(32)]
fn falls_back_to_text_for_narrow_terminals(#[case] width: usize) {
    let site = render_site();

    assert_eq!(
        execute_at_width(&site, width, "utf-8", false).stdout,
        execute(&site, &["--summary", "--output", "text"]).stdout
    );
}

#[test]
fn keeps_small_summary_tables_compact() {
    let site = PackageSite::new();

    assert_eq!(
        execute_at_width(&site, 200, "utf-8", false).stdout,
        execute(&site, &["--summary", "--output", "rich"]).stdout
    );
}

#[fixture]
fn licensed_site(#[default("MIT OR Apache-2.0 OR BSD-3-Clause")] license: &str) -> PackageSite {
    let site = PackageSite::new();
    site.write(
        "demo-1.dist-info",
        &format!("Name: demo\nVersion: 1\nLicense-Expression: {license}\n"),
    );
    site
}

fn execute_at_width(
    site: &PackageSite,
    width: usize,
    encoding: &str,
    color: bool,
) -> _pipdeptree::Execution {
    super::super::common::with_python(|python| {
        _pipdeptree::Application::new(&_pipdeptree::SystemProcessRunner)
            .with_terminal_width(Some(width))
            .run(
                python,
                &[
                    "--path",
                    site.path().to_str().unwrap(),
                    "--warn",
                    "silence",
                    "--summary",
                    "--output",
                    "rich",
                    "--encoding",
                    encoding,
                ]
                .map(ToString::to_string),
                color,
                false,
            )
    })
}

#[test]
fn measures_depth_of_a_deep_chain() {
    let site = PackageSite::new();
    let depth: u64 = 400;
    for level in 0..depth {
        let requires = if level + 1 < depth {
            format!("Requires-Dist: pkg{:04}\n", level + 1)
        } else {
            String::new()
        };
        site.write(
            &format!("pkg{level:04}-1.dist-info"),
            &format!("Name: pkg{level:04}\nVersion: 1\n{requires}"),
        );
    }

    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(value["max_depth"].as_u64(), Some(depth));
}

#[test]
fn measures_depth_through_reachable_cycles() {
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        "Name: root\nVersion: 1\nRequires-Dist: loop-a\n",
    );
    site.write(
        "loop-a-1.dist-info",
        "Name: loop-a\nVersion: 1\nRequires-Dist: loop-b\n",
    );
    site.write(
        "loop-b-1.dist-info",
        "Name: loop-b\nVersion: 1\nRequires-Dist: loop-a\n",
    );

    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (
            value["max_depth"].as_u64(),
            value["cyclic_dependencies"].as_u64()
        ),
        (Some(3), Some(2))
    );
}

#[test]
fn measures_depth_through_cycles_no_root_reaches() {
    let site = PackageSite::new();
    site.write("root-1.dist-info", "Name: root\nVersion: 1\n");
    site.write(
        "loop-a-1.dist-info",
        "Name: loop-a\nVersion: 1\nRequires-Dist: loop-b\n",
    );
    site.write(
        "loop-b-1.dist-info",
        "Name: loop-b\nVersion: 1\nRequires-Dist: loop-a\n",
    );

    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(value["max_depth"].as_u64(), Some(2));
}

#[test]
fn measures_depth_of_mutually_dependent_packages() {
    let site = PackageSite::new();
    let count: u64 = 24;
    for package in 0..count {
        let requires = (0..count)
            .filter(|other| *other != package)
            .map(|other| format!("Requires-Dist: pkg{other:02}\n"))
            .collect::<Vec<_>>()
            .concat();
        site.write(
            &format!("pkg{package:02}-1.dist-info"),
            &format!("Name: pkg{package:02}\nVersion: 1\n{requires}"),
        );
    }

    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(value["max_depth"].as_u64(), Some(count));
}

#[test]
fn counts_every_cycle_member_towards_depth() {
    let site = PackageSite::new();
    site.write(
        "root-1.dist-info",
        "Name: root\nVersion: 1\nRequires-Dist: loop-a\n",
    );
    site.write(
        "loop-a-1.dist-info",
        "Name: loop-a\nVersion: 1\nRequires-Dist: leaf\nRequires-Dist: loop-b\n",
    );
    site.write(
        "loop-b-1.dist-info",
        "Name: loop-b\nVersion: 1\nRequires-Dist: loop-a\n",
    );
    site.write("leaf-1.dist-info", "Name: leaf\nVersion: 1\n");

    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(value["max_depth"].as_u64(), Some(4));
}

#[test]
fn renders_summary_rich_ascii_for_non_unicode_encodings() {
    let site = render_site();
    let output = execute(
        &site,
        &["--summary", "--output", "rich", "--encoding", "ascii"],
    );

    assert_eq!(
        (text(&output).is_ascii(), text(&output).contains("+--")),
        (true, true)
    );
}

#[test]
fn renders_empty_summary() {
    let site = PackageSite::new();
    let output = execute(&site, &["--summary"]);

    assert_eq!(
        (
            text(&output).contains("licenses:                 none"),
            text(&output).contains("min requires-python:      n/a"),
        ),
        (true, true)
    );
}

#[rstest]
#[case::compatible_release("~=3.13")]
#[case::wildcard("==3.13.*")]
#[case::exact("==3.13")]
#[case::excluded(">=3.13,!=3.14.*,<3.16")]
fn includes_requires_python_floors(#[case] requires_python: &str) {
    let site = PackageSite::new();
    site.write(
        "higher-1.dist-info",
        &format!("Name: higher\nVersion: 1\nRequires-Python: {requires_python}\n"),
    );
    site.write(
        "floor-1.dist-info",
        "Name: floor\nVersion: 1\nRequires-Python: >=3.10\n",
    );
    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(value["min_requires_python"], "3.13");
}

#[rstest]
#[case::invalid("invalid".to_string())]
#[case::oversized(format!(">=9{}", ".0".repeat(2048)))]
fn ignores_unusable_requires_python_in_summaries(#[case] requires_python: String) {
    let site = PackageSite::new();
    site.write(
        "invalid-1.dist-info",
        &format!("Name: invalid\nVersion: 1\nRequires-Python: {requires_python}\n"),
    );
    site.write(
        "valid-1.dist-info",
        "Name: valid\nVersion: 1\nRequires-Python: >3.12\n",
    );
    let output = execute(&site, &["--summary", "--output", "json"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(value["min_requires_python"], "3.12");
}

#[test]
fn renders_resolved_summary() {
    let (_directory, lock) = lock_file(concat!(
        "lock-version = '1.0'\n",
        "[[packages]]\nname = 'root'\nversion = '1'\n",
    ));

    let text_output = super::super::common::execute(&["--summary", "from-lock", path(&lock)]);
    let json_output =
        super::super::common::execute(&["--summary", "--output", "json", "from-lock", path(&lock)]);
    let value: Value = serde_json::from_slice(&json_output.stdout).unwrap();

    assert_eq!(
        (
            text(&text_output).contains("n/a (resolved from index/lock"),
            value.as_object().unwrap().len(),
            value["total_packages"].as_u64(),
        ),
        (true, 5, Some(1))
    );
}
