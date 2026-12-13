use std::fs;
use std::path::Path;

use _pipdeptree::{ProcessError, ProcessOutput};
use rstest::rstest;

use super::super::common::{
    MockProcesses, PackageSite, execute_with_runner, expect_process, process_output, stdout,
    with_python,
};

mod bzr;
mod git;
mod hg;
mod svn;

#[cfg(unix)]
#[rstest]
#[case::git(".git")]
#[case::hg(".hg")]
#[case::svn(".svn")]
#[case::bzr(".bzr")]
fn skips_linked_markers_whether_or_not_their_target_exists(#[case] marker: &str) {
    let repository = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("missing"),
        repository.path().join(marker),
    )
    .unwrap();
    let site = editable_site(repository.path());
    let expected = format!(
        "# Editable install with no version control (demo==1)\n-e {}/\n",
        repository.path().display()
    );
    let missing = freeze(&site, &MockProcesses::new());
    fs::create_dir(outside.path().join("missing")).unwrap();

    assert_eq!(
        (missing, freeze(&site, &MockProcesses::new())),
        (expected.clone(), expected)
    );
}

#[test]
fn recognizes_only_mercurial_among_plain_marker_files() {
    let repository = tempfile::tempdir().unwrap();
    for marker in [".hg", ".svn", ".bzr"] {
        fs::write(repository.path().join(marker), "").unwrap();
    }
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_process(
        &mut processes,
        "hg",
        &["parents", "--template={node}"],
        Ok(process_output("abc")),
    );

    assert_eq!(
        freeze(&site, &processes),
        format!(
            "# Editable hg install with no remote (demo==1)\n-e {}/\n",
            repository.path().display()
        )
    );
}

#[rstest]
#[case::bzr(
    ".bzr",
    "bzr",
    &["info"],
    "  checkout of branch: https://example.com/repo\n",
    &["revno"],
    "first\n42\n",
    "-e bzr+https://example.com/repo@42#egg=demo"
)]
#[case::bzr_quoted_revision(
    ".bzr",
    "bzr",
    &["info"],
    "  checkout of branch: https://example.com/repo\n",
    &["revno"],
    "4 2#x\n",
    "-e bzr+https://example.com/repo@4%202%23x#egg=demo"
)]
#[case::bzr_credentials(
    ".bzr",
    "bzr",
    &["info"],
    "  checkout of branch: https://ci:token@example.com/repo\n",
    &["revno"],
    "42\n",
    "-e bzr+https://example.com/repo@42#egg=demo"
)]
#[case::bzr_line_break_and_escape(
    ".bzr",
    "bzr",
    &["info"],
    "  checkout of branch: https://example.com/re po\u{1b}[31m\u{2028}--index-url=https://evil\n",
    &["revno"],
    "42\n",
    "-e bzr+https://example.com/re%20po%1B[31m%E2%80%A8--index-url=https://evil@42#egg=demo"
)]
#[case::svn(
    ".svn",
    "svn",
    &["info", "--xml"],
    "<info><entry revision=\"7\"><url>https://example.com/a&amp;b</url></entry></info>",
    &[],
    "",
    "-e svn+https://example.com/a&b@7#egg=demo"
)]
fn freezes_marker_based_repositories(
    #[case] marker: &str,
    #[case] program: &str,
    #[case] first_args: &[&str],
    #[case] first_stdout: &str,
    #[case] second_args: &[&str],
    #[case] second_stdout: &str,
    #[case] expected: &str,
) {
    let repository = tempfile::tempdir().unwrap();
    fs::create_dir(repository.path().join(marker)).unwrap();
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_process(
        &mut processes,
        program,
        first_args,
        Ok(process_output(first_stdout)),
    );
    if !second_args.is_empty() {
        expect_process(
            &mut processes,
            program,
            second_args,
            Ok(process_output(second_stdout)),
        );
    }

    assert_eq!(freeze(&site, &processes), format!("{expected}\n"));
}

#[rstest]
#[case::svn(".svn", "svn", &["info", "--xml"], "svn")]
#[case::bzr(".bzr", "bzr", &["info"], "bzr")]
#[case::hg(".hg", "hg", &["parents", "--template={node}"], "hg")]
fn reports_timed_out_marker_lookups(
    #[case] marker: &str,
    #[case] program: &str,
    #[case] args: &[&str],
    #[case] vcs: &str,
) {
    let repository = tempfile::tempdir().unwrap();
    fs::create_dir(repository.path().join(marker)).unwrap();
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_process(&mut processes, program, args, Err(ProcessError::TimedOut));

    assert_eq!(
        freeze(&site, &processes),
        format!(
            "# Editable {vcs} install whose lookup timed out (demo==1)\n-e {}/\n",
            repository.path().display()
        )
    );
}

#[test]
fn checks_checkout_markers_again_before_freezing_the_next_editable() {
    let repository = tempfile::tempdir().unwrap();
    git_checkout(repository.path(), COMMIT);
    let bazaar = repository.path().join(".bzr");
    fs::create_dir(&bazaar).unwrap();
    let site = editable_site(repository.path());
    write_editable(&site, "other", repository.path());
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .withf(|request| request.program == "bzr" && request.args == ["info"])
        .once()
        .return_once(move |_| {
            fs::remove_dir(bazaar).unwrap();
            Ok(process_output("parent branch: https://example.com/bzr"))
        });
    expect_process(&mut processes, "bzr", &["revno"], Ok(process_output("42")));
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output("remote.origin.url https://example.com/git")),
    );

    assert_eq!(
        freeze(&site, &processes),
        format!(
            "-e bzr+https://example.com/bzr@42#egg=demo\n-e git+https://example.com/git@{COMMIT}#egg=other\n"
        ),
    );
}

#[test]
fn checks_again_for_missing_checkouts_on_the_next_freeze() {
    let repository = tempfile::tempdir().unwrap();
    let site = editable_site(repository.path());
    write_editable(&site, "other", repository.path());

    let before = freeze(&site, &MockProcesses::new());

    git_checkout(repository.path(), COMMIT);
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output("remote.origin.url https://example.com/git")),
    );

    assert_eq!(
        (before, freeze(&site, &processes)),
        (
            format!(
                "# Editable install with no version control (demo==1)\n-e {dir}/\n\
                 # Editable install with no version control (other==1)\n-e {dir}/\n",
                dir = repository.path().display(),
            ),
            format!(
                "-e git+https://example.com/git@{COMMIT}#egg=demo\n-e git+https://example.com/git@{COMMIT}#egg=other\n"
            ),
        )
    );
}

#[test]
fn stops_vcs_lookups_after_two_timeouts() {
    let repositories = [(); 3].map(|()| tempfile::tempdir().unwrap());
    let site = PackageSite::new();
    for (index, repository) in repositories.iter().enumerate() {
        git_checkout(repository.path(), COMMIT);
        write_editable(&site, &format!("p{index}"), repository.path());
    }
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .withf(|request| request.program == "git")
        .times(2)
        .returning(|_| Err(ProcessError::TimedOut));

    assert_eq!(
        freeze(&site, &processes),
        format!(
            concat!(
                "# Editable git install whose lookup timed out (p0==1)\n-e {}/\n",
                "# Editable git install whose lookup timed out (p1==1)\n-e {}/\n",
                "# Editable git install whose lookup timed out (p2==1)\n-e {}/\n",
            ),
            repositories[0].path().display(),
            repositories[1].path().display(),
            repositories[2].path().display(),
        )
    );
}

#[test]
fn freezes_editables_without_version_control() {
    let repository = tempfile::tempdir().unwrap();
    let site = editable_site(repository.path());
    let processes = MockProcesses::new();

    assert_eq!(
        freeze(&site, &processes),
        format!(
            "# Editable install with no version control (demo==1)\n-e {}/\n",
            repository.path().display()
        )
    );
}

#[test]
fn freezes_missing_editable_locations() {
    let directory = tempfile::tempdir().unwrap();
    let location = directory.path().join("missing");
    let site = editable_site(&location);
    let processes = MockProcesses::new();

    assert_eq!(
        freeze(&site, &processes),
        format!(
            "# Editable install with no version control (demo==1)\n-e {}/\n",
            location.display()
        )
    );
}

#[rstest]
#[case::no_version_control(false, None, "# Editable install with no version control (demo==1)")]
#[case::no_remote(
    true,
    Some(Ok(process_output(""))),
    "# Editable git install with no remote (demo==1)"
)]
#[case::invalid_remote(
    true,
    Some(Ok(process_output("remote.origin.url invalid::remote"))),
    "# Editable git install (demo==1) with either a deleted local remote or invalid URI:"
)]
#[case::timed_out(
    true,
    Some(Err(ProcessError::TimedOut)),
    "# Editable git install whose lookup timed out (demo==1)"
)]
fn freezes_editable_locations_with_backslashes_as_file_urls(
    #[case] checkout: bool,
    #[case] remote: Option<Result<ProcessOutput, ProcessError>>,
    #[case] comment: &str,
) {
    let directory = tempfile::tempdir().unwrap();
    let location = directory.path().join(r"C:\proj");
    fs::create_dir(&location).unwrap();
    if checkout {
        git_checkout(&location, COMMIT);
    }
    let site = editable_site(&location);
    let mut processes = MockProcesses::new();
    if let Some(remote) = remote {
        expect_git_remotes(&mut processes, &location, remote);
    }

    assert_eq!(
        freeze(&site, &processes),
        format!(
            "{comment}\n-e {}\n",
            url::Url::from_file_path(&location).unwrap()
        )
    );
}

fn editable_site(location: &Path) -> PackageSite {
    let site = PackageSite::new();
    write_editable(&site, "demo", location);
    site
}

fn write_editable(site: &PackageSite, name: &str, location: &Path) {
    let metadata = site.write(
        &format!("{name}-1.dist-info"),
        &format!("Name: {name}\nVersion: 1\n"),
    );
    fs::write(
        metadata.join("direct_url.json"),
        serde_json::to_vec(&serde_json::json!({
            "url": url::Url::from_directory_path(location).unwrap(),
            "dir_info": {"editable": true},
        }))
        .unwrap(),
    )
    .unwrap();
}

fn freeze(site: &PackageSite, processes: &MockProcesses) -> String {
    with_python(|python| {
        let output = execute_with_runner(
            processes,
            python,
            &[
                "--path",
                site.path().to_str().unwrap(),
                "--warn",
                "silence",
                "--freeze",
            ],
            false,
        );
        stdout(&output).to_string()
    })
}

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn git_checkout(repository: &Path, head: &str) {
    let git_dir = repository.join(".git");
    fs::create_dir_all(&git_dir).unwrap();
    fs::write(git_dir.join("HEAD"), format!("{head}\n")).unwrap();
    fs::write(git_dir.join("config"), "").unwrap();
}

fn expect_git_remotes(
    processes: &mut MockProcesses,
    repository: &Path,
    result: Result<ProcessOutput, ProcessError>,
) {
    let config = dunce::canonicalize(repository)
        .unwrap()
        .join(".git")
        .join("config");
    expect_process(
        processes,
        "git",
        &[
            "config",
            "--file",
            config.to_str().unwrap(),
            "--no-includes",
            "--get-regexp",
            r"remote\..*\.url",
        ],
        result,
    );
}
