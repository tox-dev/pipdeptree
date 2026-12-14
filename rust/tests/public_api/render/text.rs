use std::fmt::Write as _;
use std::time::{Duration, Instant};

use _pipdeptree::{Execution, SystemProcessRunner};

use super::{
    crossed_cycle_site, excluded_extra_site, execute, layered_site, lock_file, path, render_site,
    self_extra_site, text, write_requiring,
};
use rstest::rstest;

#[rstest]
#[case::unicode(&[], "├──")]
#[case::ascii(&["--encoding", "ascii"], "  - ")]
#[case::depth(
    &["--depth", "0", "--all"],
    "child==1\ngraph==1\nleaf==1\nother==1\nroot==1\nunique==1\n"
)]
#[case::reverse(
    &["--reverse", "--depth", "1"],
    concat!(
        "child==1\n├── other==1 [requires: child]\n└── root==1 [requires: child>=2]\n",
        "graph==1\nleaf==1\n└── unique==1 [requires: leaf, extra: feature]\n",
        "missing==?\n└── root==1 [requires: missing]\n"
    )
)]
fn renders_text_modes(#[case] args: &[&str], #[case] expected: &str) {
    let site = render_site();
    let output = execute(&site, args);

    if args.first() == Some(&"--depth") || args.first() == Some(&"--reverse") {
        assert_eq!(text(&output), expected);
    } else {
        assert!(text(&output).contains(expected));
    }
}

#[test]
fn interleaves_missing_reverse_roots_alphabetically() {
    let site = super::PackageSite::new();
    site.write(
        "alpha-1.dist-info",
        "Name: alpha\nVersion: 1\nRequires-Dist: aa-missing\n",
    );
    site.write(
        "beta-1.dist-info",
        "Name: beta\nVersion: 1\nRequires-Dist: aa-missing\n",
    );
    site.write("zz-1.dist-info", "Name: zz\nVersion: 1\n");

    let output = execute(&site, &["--reverse"]);

    assert_eq!(
        text(&output),
        concat!(
            "aa-missing==?\n",
            "├── alpha==1 [requires: aa-missing]\n",
            "└── beta==1 [requires: aa-missing]\n",
            "zz==1\n",
        )
    );
}

#[rstest]
#[case::text(&[], false)]
#[case::reverse(&["--reverse"], false)]
#[case::rich(&["--output", "rich"], true)]
fn quotes_root_names_with_nonstandard_initials(#[case] args: &[&str], #[case] color: bool) {
    let site = super::PackageSite::new();
    site.write("local-1.dist-info", "Name: ~local\nVersion: 1\n");
    let output = super::execute_with(&SystemProcessRunner, &site, args, color);

    assert!(text(&output).contains("\"~local\""));
}

#[test]
fn renders_resolved_text_and_rich_color() {
    let (_directory, lock) = lock_file(concat!(
        "lock-version = '1.0'\n",
        "[[packages]]\nname = 'root'\nversion = '1'\n",
        "dependencies = [{ name = 'child' }]\n",
        "[[packages]]\nname = 'child'\nversion = '2'\n",
    ));

    let site = super::PackageSite::new();
    let output = super::execute_with(
        &_pipdeptree::SystemProcessRunner,
        &site,
        &["--output", "rich", "from-lock", path(&lock)],
        true,
    );
    let candidate = anstyle::AnsiColor::Green.on_default().bold();

    assert_eq!(
        (
            text(&output).contains("root"),
            text(&output).contains("candidate:"),
            text(&output).contains(&format!("{candidate}2{candidate:#}")),
        ),
        (true, true, true)
    );
}

#[test]
fn colors_reverse_requirements() {
    let site = render_site();
    let output = super::execute_with(
        &_pipdeptree::SystemProcessRunner,
        &site,
        &["--output", "rich", "--reverse", "--depth", "1"],
        true,
    );
    let constraint = anstyle::AnsiColor::BrightBlue.on_default();

    assert_eq!(
        (
            output.code,
            text(&output).contains("requires:"),
            text(&output).contains(&format!("{constraint}child{constraint:#}")),
        ),
        (0, true, true)
    );
}

#[test]
fn marks_unique_conflicts_and_reverse_cycles() {
    let site = super::PackageSite::new();
    site.write(
        "first-1.dist-info",
        "Name: first\nVersion: 1\nRequires-Dist: second>=2\n",
    );
    site.write(
        "second-1.dist-info",
        "Name: second\nVersion: 1\nRequires-Dist: first\n",
    );

    let rich = execute(
        &site,
        &["--output", "rich", "--computed", "unique-deps-count"],
    );
    let reverse = execute(&site, &["--reverse"]);

    assert_eq!(
        (text(&rich).contains("⚠ ⭐ second"), text(&reverse),),
        (
            true,
            concat!(
                "first==1\n",
                "└── second==1 [requires: first]\n",
                "    └── first==1 [requires: second>=2] (*)\n",
                "second==1\n",
                "└── first==1 [requires: second>=2]\n",
                "    └── second==1 [requires: first] (*)\n",
            )
        )
    );
}

#[rstest]
#[case::text(&[] as &[&str])]
#[case::rich(&["--output", "rich"])]
#[case::freeze(&["--freeze"])]
#[case::reverse(&["--reverse"])]
#[case::reverse_freeze(&["--reverse", "--freeze"])]
fn prints_each_edge_of_a_root_once(#[case] args: &[&str]) {
    let site = layered_site(20);
    let output = execute(&site, args);

    assert_eq!(text(&output).lines().count(), 1 + 20 * 19 / 2);
}

#[rstest]
#[case::text(
    &[] as &[&str],
    concat!(
        "a==1\n",
        "├── x [required: Any, installed: 1]\n",
        "│   └── y [required: Any, installed: 1]\n",
        "│       ├── w [required: Any, installed: 1]\n",
        "│       └── x [required: Any, installed: 1] (*)\n",
        "└── y [required: Any, installed: 1] (*)\n",
    )
)]
#[case::freeze(
    &["--freeze"],
    "a==1\n  x==1\n    y==1\n      w==1\n      x==1\n  y==1\n"
)]
#[case::reverse(
    &["--reverse", "--packages", "w"],
    concat!(
        "w==1\n",
        "└── y==1 [requires: w]\n",
        "    ├── a==1 [requires: y]\n",
        "    └── x==1 [requires: y]\n",
        "        ├── a==1 [requires: x]\n",
        "        └── y==1 [requires: x] (*)\n",
    )
)]
fn keeps_every_edge_of_a_cycle(#[case] args: &[&str], #[case] expected: &str) {
    let site = crossed_cycle_site();
    let output = execute(&site, args);
    let limited = execute(&site, &[args, &["--depth", "10"]].concat());

    assert_eq!(text(&output), expected);
    assert_eq!(text(&limited), expected);
}

// Nothing outside x and y requires them, so no root of the rest of the environment reaches them.
#[rstest]
#[case::text(
    &[("a", &[] as &[&str]), ("x", &["y"]), ("y", &["x", "z"]), ("z", &[])],
    &[] as &[&str],
    concat!(
        "a==1\n",
        "x==1\n",
        "└── y [required: Any, installed: 1]\n",
        "    ├── x [required: Any, installed: 1] (*)\n",
        "    └── z [required: Any, installed: 1]\n",
        "y==1\n",
        "├── x [required: Any, installed: 1]\n",
        "│   └── y [required: Any, installed: 1] (*)\n",
        "└── z [required: Any, installed: 1]\n",
    )
)]
#[case::freeze(
    &[("a", &[] as &[&str]), ("x", &["y"]), ("y", &["x", "z"]), ("z", &[])],
    &["--freeze"],
    "a==1\nx==1\n  y==1\n    x==1\n    z==1\ny==1\n  x==1\n    y==1\n  z==1\n"
)]
#[case::reverse(
    &[("a", &[] as &[&str]), ("w", &["x"]), ("x", &["y"]), ("y", &["x"])],
    &["--reverse"],
    concat!(
        "a==1\n",
        "x==1\n",
        "├── w==1 [requires: x]\n",
        "└── y==1 [requires: x]\n",
        "    └── x==1 [requires: y] (*)\n",
        "y==1\n",
        "└── x==1 [requires: y]\n",
        "    ├── w==1 [requires: x]\n",
        "    └── y==1 [requires: x] (*)\n",
    )
)]
#[case::reverse_freeze(
    &[("a", &[] as &[&str]), ("w", &["x"]), ("x", &["y"]), ("y", &["x"])],
    &["--reverse", "--freeze"],
    "a==1\nx==1\n  w==1\n  y==1\n    x==1\ny==1\n  x==1\n    w==1\n    y==1\n"
)]
#[case::reverse_below_missing(
    &[("a", &[] as &[&str]), ("x", &["m", "y"]), ("y", &["x"])],
    &["--reverse"],
    concat!(
        "a==1\n",
        "m==?\n",
        "└── x==1 [requires: m]\n",
        "    └── y==1 [requires: x]\n",
        "        └── x==1 [requires: y] (*)\n",
    )
)]
#[case::only_cycles(
    &[("x", &["y"] as &[&str]), ("y", &["x", "z"]), ("z", &[])],
    &["--depth", "0"],
    "x==1\ny==1\n"
)]
#[case::self_requirement(
    &[("a", &[] as &[&str]), ("s", &["s"])],
    &[] as &[&str],
    "a==1\ns==1\n└── s [required: Any, installed: 1] (*)\n"
)]
fn lists_a_cycle_no_root_reaches(
    #[case] packages: &[(&str, &[&str])],
    #[case] args: &[&str],
    #[case] expected: &str,
) {
    let site = super::PackageSite::new();
    for (name, requires) in packages {
        write_requiring(&site, name, requires);
    }
    let output = execute(&site, args);

    assert_eq!(text(&output), expected);
}

#[rstest]
#[case::text(
    &[] as &[&str],
    concat!(
        "web==1\n",
        "└── helper [required: Any, installed: 1]\n",
        "    └── helper [required: Any, installed: 1]\n",
        "        └── cryptography [required: Any, installed: 1, extra: x]\n",
        "            └── cffi [required: Any, installed: 1]\n",
    )
)]
#[case::freeze(
    &["--freeze"],
    "web==1\n  helper==1\n    helper==1\n      cryptography==1\n        cffi==1\n"
)]
#[case::reverse(
    &["--reverse"],
    concat!(
        "cffi==1\n",
        "└── cryptography==1 [requires: cffi]\n",
        "    └── helper==1 [requires: cryptography, extra: x]\n",
        "        └── helper==1 [requires: helper]\n",
        "            ├── helper==1 [requires: helper] (*)\n",
        "            └── web==1 [requires: helper]\n",
    )
)]
#[case::root(
    &["--exclude", "web"],
    concat!(
        "helper==1\n",
        "├── cryptography [required: Any, installed: 1, extra: x]\n",
        "│   └── cffi [required: Any, installed: 1]\n",
        "└── helper [required: Any, installed: 1] (*)\n",
    )
)]
#[case::root_without_extras(
    &["--exclude", "web", "--extras", "none"],
    concat!(
        "cryptography==1\n",
        "└── cffi [required: Any, installed: 1]\n",
        "helper==1\n",
        "└── helper [required: Any, installed: 1]\n",
        "    └── cryptography [required: Any, installed: 1, extra: x]\n",
        "        └── cffi [required: Any, installed: 1]\n",
    )
)]
fn lists_what_an_extra_adds_below_its_own_package(#[case] args: &[&str], #[case] expected: &str) {
    let site = self_extra_site();
    let output = execute(&site, args);

    assert_eq!(text(&output), expected);
}

#[test]
fn lists_what_an_extra_adds_below_its_own_package_in_rich() {
    let site = self_extra_site();
    let output = execute(&site, &["--output", "rich"]);

    assert!(text(&output).contains("cffi"), "{}", text(&output));
}

// Each extra of core requests the next one, and only the last selects leaf, so listing what the
// extras add nests one level per extra.
#[test]
fn nests_a_chain_of_extras_one_level_per_extra() {
    let site = super::PackageSite::new();
    write_requiring(&site, "app", &["core[e1]"]);
    site.write(
        "core-1.dist-info",
        concat!(
            "Name: core\n",
            "Version: 1\n",
            "Provides-Extra: e1\n",
            "Provides-Extra: e2\n",
            "Provides-Extra: e3\n",
            "Requires-Dist: core[e2]; extra == 'e1'\n",
            "Requires-Dist: core[e3]; extra == 'e2'\n",
            "Requires-Dist: leaf; extra == 'e3'\n",
        ),
    );
    write_requiring(&site, "leaf", &[] as &[&str]);

    let output = execute(&site, &["--encoding", "ascii"]);

    assert_eq!(
        text(&output),
        concat!(
            "app==1\n",
            "  - core [required: Any, installed: 1]\n",
            "    - core [required: Any, installed: 1, extra: e1]\n",
            "      - core [required: Any, installed: 1, extra: e2]\n",
            "        - leaf [required: Any, installed: 1, extra: e3]\n",
        )
    );
}

// a requires b and z, b requires c, c requires a, and z requires a: with three levels the line
// c -> a is the last one shown, and the walk must still know a is above z -> a.
#[rstest]
#[case::forward(
    &["--packages", "a", "--depth", "3"],
    concat!(
        "a==1\n",
        "  - b [required: Any, installed: 1]\n",
        "    - c [required: Any, installed: 1]\n",
        "      - a [required: Any, installed: 1]\n",
        "  - z [required: Any, installed: 1]\n",
        "    - a [required: Any, installed: 1] (*)\n",
    )
)]
#[case::reverse(
    &["--packages", "a", "--depth", "3", "--reverse"],
    concat!(
        "a==1\n",
        "  - c==1 [requires: a]\n",
        "    - b==1 [requires: c]\n",
        "      - a==1 [requires: b]\n",
        "  - z==1 [requires: a]\n",
        "    - a==1 [requires: z] (*)\n",
    )
)]
fn closes_a_cycle_on_the_last_level_depth_shows(#[case] args: &[&str], #[case] expected: &str) {
    let site = super::PackageSite::new();
    write_requiring(&site, "a", &["b", "z"]);
    write_requiring(&site, "b", &["c"]);
    write_requiring(&site, "c", &["a"]);
    write_requiring(&site, "z", &["a"]);
    let output = execute(
        &site,
        &args
            .iter()
            .copied()
            .chain(["--encoding", "ascii"])
            .collect::<Vec<_>>(),
    );

    assert_eq!(
        text(&output).split("\nb==").next().unwrap(),
        expected.trim_end()
    );
}

#[test]
fn closes_a_reverse_cycle_through_a_package_without_dependents() {
    let site = excluded_extra_site();
    let output = execute(&site, &["--reverse", "--exclude", "hid"]);

    assert_eq!(
        text(&output),
        concat!(
            "child==1\n",
            "├── p==1 [requires: child, extra: e1]\n",
            "└── q==1 [requires: child]\n",
            "    └── p==1 [requires: q]\n",
            "        └── child==1 [requires: p] (*)\n",
            "p==1\n",
            "└── child==1 [requires: p]\n",
            "    ├── p==1 [requires: child, extra: e1]\n",
            "    └── q==1 [requires: child]\n",
            "        └── p==1 [requires: q] (*)\n",
            "q==1\n",
            "└── p==1 [requires: q]\n",
            "    └── child==1 [requires: p]\n",
            "        ├── p==1 [requires: child, extra: e1]\n",
            "        └── q==1 [requires: child] (*)\n",
        )
    );
}

#[test]
fn expands_a_repeated_subtree_again_where_depth_leaves_more_levels() {
    let site = super::PackageSite::new();
    write_requiring(&site, "a", &["b", "c"]);
    write_requiring(&site, "b", &["c"]);
    write_requiring(&site, "c", &["d"]);
    write_requiring(&site, "d", &["e"]);
    write_requiring(&site, "e", &[] as &[&str]);

    let output = execute(&site, &["--depth", "3", "--encoding", "ascii"]);

    assert_eq!(
        text(&output),
        concat!(
            "a==1\n",
            "  - b [required: Any, installed: 1]\n",
            "    - c [required: Any, installed: 1]\n",
            "      - d [required: Any, installed: 1]\n",
            "  - c [required: Any, installed: 1]\n",
            "    - d [required: Any, installed: 1]\n",
            "      - e [required: Any, installed: 1]\n",
        )
    );
}

#[rstest]
#[case::text(&[])]
#[case::rich(&["--output", "rich"])]
#[case::freeze(&["--freeze"])]
fn lists_a_complete_subtree_once_with_a_depth_limit(#[case] args: &[&str]) {
    let site = super::PackageSite::new();
    write_requiring(&site, "app", &["plugin", "shared"]);
    write_requiring(&site, "plugin", &["shared"]);
    write_requiring(&site, "shared", &["support"]);
    write_requiring(&site, "support", &[] as &[&str]);

    let unlimited = execute(&site, args);
    let limited = execute(&site, &[args, &["--depth", "3"]].concat());

    assert_eq!(text(&limited).matches("support").count(), 1);
    assert_eq!(text(&limited), text(&unlimited));
}

#[rstest]
#[case::plain(&["library", "plugin"], "3")]
#[case::cycle(&["library", "plugin", "shared"], "10")]
fn lists_a_complete_subtree_once_in_reverse_with_a_depth_limit(
    #[case] requirements: &[&str],
    #[case] depth: &str,
) {
    let site = super::PackageSite::new();
    write_requiring(&site, "library", &[] as &[&str]);
    write_requiring(&site, "plugin", &["library"]);
    write_requiring(&site, "shared", requirements);
    write_requiring(&site, "tool", &["shared"]);

    let unlimited = execute(&site, &["--reverse"]);
    let limited = execute(&site, &["--reverse", "--depth", depth]);

    assert_eq!(text(&limited).matches("tool").count(), 1);
    assert_eq!(text(&limited), text(&unlimited));
}

#[test]
fn reopens_a_cycle_that_can_now_reach_a_truncated_branch() {
    let site = super::PackageSite::new();
    write_requiring(&site, "app", &["adapter", "cycle"]);
    write_requiring(&site, "adapter", &["bridge"]);
    write_requiring(&site, "bridge", &["core"]);
    write_requiring(&site, "core", &["cycle", "plugin"]);
    write_requiring(&site, "cycle", &["core"]);
    write_requiring(&site, "plugin", &["support"]);
    write_requiring(&site, "support", &["tool"]);
    write_requiring(&site, "tool", &["utility"]);
    write_requiring(&site, "utility", &[] as &[&str]);

    let output = execute(&site, &["--depth", "6", "--encoding", "ascii"]);

    assert!(text(&output).ends_with("            - utility [required: Any, installed: 1]\n"));
}

// Every line that shows r -> hub asks which requirements hub would list for those extras, and
// hub files 75,000 under them, across 20 packages so the list needs a real sort; selecting and
// sorting it on each of the 75,000 lines overruns the budget, in an optimized build too.
#[rstest]
#[case::text(&[], "required: <")]
#[case::rich(&["--output", "rich"], "required: <")]
#[case::json_tree(&["--output", "json-tree"], "\"required_version\": \"<")]
fn selects_the_children_of_an_edge_once(#[case] args: &[&str], #[case] requirement: &str) {
    let extras = (0..5)
        .map(|number| format!("x{number}"))
        .collect::<Vec<_>>();
    let marker = extras
        .iter()
        .map(|extra| format!("extra == '{extra}'"))
        .collect::<Vec<_>>()
        .join(" or ");
    let site = super::PackageSite::new();
    for (name, requires) in [
        (
            "r",
            requirements(&format!("hub[{}]", extras.join(",")), 75_000, ""),
        ),
        ("hub", leaves(15_000, &format!("; {marker}"))),
    ] {
        site.write(
            &format!("{name}-1.dist-info"),
            &format!("Name: {name}\nVersion: 1\n{requires}"),
        );
    }
    for number in 0..20 {
        write_requiring(&site, &format!("leaf{number}"), &[] as &[&str]);
    }
    let (output, elapsed) = execute_timed(&site, args);

    assert_eq!(
        (text(&output).matches(requirement).count(), elapsed < BUDGET),
        (75_000 + 15_000 * 5, true),
        "took {elapsed:?}"
    );
}

// Each specifier check clones the installed version, one allocation per string segment of its
// local label, and each of the 10,000 top-level packages shows the lib -> ghost edge in its own
// tree. The version stays within the 255-byte cap, or ghost would count as not installed and skip
// the check, and every specifier holds, so no check stops early. The requirement fills the
// 4096-byte cap.
#[test]
fn checks_each_rich_edge_for_conflicts_once() {
    let site = super::PackageSite::new();
    for number in 0..10_000 {
        write_requiring(&site, &format!("app{number}"), &["lib"]);
    }
    site.write(
        "lib-1.dist-info",
        &format!(
            "Name: lib\nVersion: 1\nRequires-Dist: ghost{}\n",
            vec![">0"; 1364].join(",")
        ),
    );
    site.write(
        "ghost-1.dist-info",
        &format!("Name: ghost\nVersion: 1+{}\n", vec!["a"; 126].join(".")),
    );
    let (output, elapsed) = execute_timed(&site, &["--output", "rich"]);

    assert_eq!(
        (text(&output).matches("1+a.").count(), elapsed < BUDGET),
        (10_000, true),
        "took {elapsed:?}"
    );
}

// A package appears on a line for every edge that reaches it, so building its metadata suffix
// on every line costs the edges times the stored value's length, blanks included; the sizes
// keep that cost over the budget in an optimized build too.
#[rstest]
#[case::forward(&[])]
#[case::reverse(&["--reverse"])]
#[case::rich(&["--output", "rich"])]
fn builds_padded_metadata_suffix_once_per_package(#[case] args: &[&str]) {
    const BLANKS: usize = 3_000_000;
    const EDGES: usize = 20_000;
    let license = format!("License-Expression: a{}b\n", " ".repeat(BLANKS));
    let requires = (0..EDGES)
        .map(|number| format!("Requires-Dist: leaf!={number}\n"))
        .collect::<Vec<_>>()
        .concat();
    let site = super::PackageSite::new();
    site.write(
        "app-1.dist-info",
        &format!("Name: app\nVersion: 1\n{license}{requires}"),
    );
    site.write(
        "leaf-1.dist-info",
        &format!("Name: leaf\nVersion: 1\n{license}"),
    );

    let args = [
        &["--path", super::path(site.path()), "--metadata", "license"],
        args,
    ]
    .concat();
    let (output, elapsed) = super::with_python(|python| {
        let start = Instant::now();
        let output = super::execute_with_runner(&SystemProcessRunner, python, &args, false);
        (output, start.elapsed())
    });

    assert_eq!(
        (
            text(&output).matches(" (a b License)").count(),
            elapsed < Duration::from_secs(4),
        ),
        (1 + EDGES, true),
        "took {elapsed:?}"
    );
}

const BUDGET: Duration = Duration::from_secs(10);

// The clock starts once this test holds the interpreter, so time spent waiting for other tests
// does not count against the budget.
fn execute_timed(site: &super::PackageSite, args: &[&str]) -> (Execution, Duration) {
    let args = [&["--path", path(site.path()), "--warn", "silence"], args].concat();
    super::with_python(|python| {
        let start = Instant::now();
        let output = super::execute_with_runner(&SystemProcessRunner, python, &args, false);
        (output, start.elapsed())
    })
}

fn requirements(name: &str, count: usize, marker: &str) -> String {
    (1..=count).fold(String::new(), |mut lines, number| {
        let _ = writeln!(lines, "Requires-Dist: {name}<{number}{marker}");
        lines
    })
}

fn leaves(count: usize, marker: &str) -> String {
    (1..=count).fold(String::new(), |mut lines, number| {
        let _ = writeln!(lines, "Requires-Dist: leaf{}<{number}{marker}", number % 20);
        lines
    })
}

#[rstest]
#[case::text(&[], "", " [")]
#[case::rich(&["--output", "rich"], "", " required")]
#[case::freeze(&["--freeze"], "", "==")]
#[case::json_tree(&["--json-tree"], "\"key\": \"", "\"")]
fn lists_only_what_each_extra_adds(
    #[case] args: &[&str],
    #[case] prefix: &str,
    #[case] suffix: &str,
) {
    let site = super::PackageSite::new();
    write_requiring(&site, "app", &["lib[a]", "lib[b]", "lib[x]", "lib[x,y]"]);
    write_requiring(
        &site,
        "lib",
        &[
            "base",
            "cli; extra == 'x'",
            "theme; extra == 'y'",
            "absent; extra == 'a'",
            "hidden; extra == 'b'",
        ],
    );
    for name in ["base", "cli", "theme", "hidden"] {
        write_requiring(&site, name, &[] as &[&str]);
    }

    let output = execute(&site, &[args, &["--exclude", "hidden"]].concat());

    assert_eq!(
        ["lib", "base", "cli", "theme", "absent", "hidden"].map(|name| text(&output)
            .matches(&format!("{prefix}{name}{suffix}"))
            .count()),
        [4, 1, 1, 1, 0, 0],
        "{}",
        text(&output)
    );
}
