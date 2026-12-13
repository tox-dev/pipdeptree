use std::fs;
use std::path::Path;

use _pipdeptree::{ProcessError, ProcessOutput};
use rstest::rstest;

use super::super::super::common::{
    MockProcesses, PackageSite, execute_with_runner, process_output, stdout, with_python,
};
use super::{COMMIT, editable_site, expect_git_remotes, freeze, git_checkout, write_editable};

#[rstest]
#[case::plain("packages/demo", "packages/demo")]
#[cfg_attr(unix, case::trailing_backslash(r"packages/demo\", r"packages/demo\\&"))]
fn freezes_editable_git_subdirectories(#[case] path: &str, #[case] expected: &str) {
    let repository = tempfile::tempdir().unwrap();
    let project = repository.path().join(path);
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("pyproject.toml"), "").unwrap();
    git_checkout(repository.path(), COMMIT);
    let site = editable_site(&project);
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output(
            "remote.upstream.url git@example.com:owner/repo.git\nremote.origin.url https://example.com/repo\n",
        )),
    );

    assert_eq!(
        freeze(&site, &processes),
        format!("-e git+https://example.com/repo@{COMMIT}#egg=demo&subdirectory={expected}\n")
    );
}

#[rstest]
#[case::no_remote(
    Ok(process_output("")),
    "# Editable git install with no remote (demo==1)"
)]
#[case::failed_remote(
    Ok(ProcessOutput { success: false, stdout: Vec::new(), stderr: Vec::new() }),
    "# Editable git install with no remote (demo==1)"
)]
#[case::unstartable_remote(
    Err(ProcessError::Failed("permission denied".to_string())),
    "# Editable git install with no remote (demo==1)"
)]
#[case::missing_git(Err(ProcessError::NotFound), "-e ")]
#[case::invalid_remote(
    Ok(process_output("remote.origin.url invalid::remote")),
    "# Editable git install (demo==1) with either a deleted local remote or invalid URI:"
)]
#[case::timed_out_remote(
    Err(ProcessError::TimedOut),
    "# Editable git install whose lookup timed out (demo==1)"
)]
fn reports_git_remote_failures(
    #[case] remote: Result<ProcessOutput, ProcessError>,
    #[case] expected: &str,
) {
    let repository = tempfile::tempdir().unwrap();
    git_checkout(repository.path(), COMMIT);
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_git_remotes(&mut processes, repository.path(), remote);

    assert!(freeze(&site, &processes).starts_with(expected));
}

#[rstest]
#[case::detached(COMMIT, &[], None, true)]
#[case::uppercase_detached("0123456789ABCDEF0123456789ABCDEF01234567", &[], None, true)]
#[case::sha256(&"ab".repeat(32), &[], None, true)]
#[case::loose_branch("ref: refs/heads/main", &[("refs/heads/main", COMMIT)], None, true)]
#[case::packed_branch(
    "ref: refs/heads/main",
    &[],
    Some("# pack-refs with: peeled\n1111111111111111111111111111111111111111 refs/heads/other\n0123456789abcdef0123456789abcdef01234567 refs/heads/main\n^2222222222222222222222222222222222222222\n"),
    true
)]
#[case::unborn_branch("ref: refs/heads/main", &[], None, false)]
#[case::not_an_object_id("a b/c", &[], None, false)]
#[case::short_object_id("0123456789abcdef", &[], None, false)]
#[case::symbolic_loose_ref("ref: refs/heads/main", &[("refs/heads/main", "ref: refs/heads/other")], None, false)]
#[case::outside_refs("ref: HEAD.lock", &[("HEAD.lock", COMMIT)], None, false)]
#[case::parent_component("ref: refs/../../outside", &[], None, false)]
#[case::empty_component("ref: refs//heads/main", &[("refs/heads/main", COMMIT)], None, false)]
#[case::backslash("ref: refs/heads\\main", &[], None, false)]
fn reads_head_as_data(
    #[case] head: &str,
    #[case] refs: &[(&str, &str)],
    #[case] packed: Option<&str>,
    #[case] resolved: bool,
) {
    let repository = tempfile::tempdir().unwrap();
    git_checkout(repository.path(), head);
    let git_dir = repository.path().join(".git");
    for (name, value) in refs {
        let path = git_dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("{value}\n")).unwrap();
    }
    if let Some(packed) = packed {
        fs::write(git_dir.join("packed-refs"), packed).unwrap();
    }
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output("remote.origin.url https://example.com/repo")),
    );
    let expected_commit = if head.len() == 64 {
        head.to_string()
    } else {
        COMMIT.to_string()
    };

    let expected = if resolved {
        format!("-e git+https://example.com/repo@{expected_commit}#egg=demo")
    } else {
        "# Editable git install with no remote (demo==1)".to_string()
    };

    assert!(freeze(&site, &processes).starts_with(&expected));
}

#[rstest]
#[case::relative(false, "../main/.git/worktrees/feature")]
#[case::absolute(true, "main/.git/worktrees/feature")]
fn reads_linked_worktrees_from_the_common_git_directory(
    #[case] absolute: bool,
    #[case] pointer: &str,
) {
    let directory = tempfile::tempdir().unwrap();
    let main = directory.path().join("main");
    let worktree = directory.path().join("feature");
    fs::create_dir(&worktree).unwrap();
    git_checkout(&main, COMMIT);
    let private = main.join(".git/worktrees/feature");
    fs::create_dir_all(&private).unwrap();
    fs::write(private.join("HEAD"), "ref: refs/heads/feature\n").unwrap();
    fs::write(private.join("commondir"), "../..\n").unwrap();
    fs::create_dir_all(main.join(".git/refs/heads")).unwrap();
    fs::write(main.join(".git/refs/heads/feature"), format!("{COMMIT}\n")).unwrap();
    let pointer = if absolute {
        directory.path().join(pointer).display().to_string()
    } else {
        pointer.to_string()
    };
    fs::write(worktree.join(".git"), format!("gitdir: {pointer}\n")).unwrap();
    let site = editable_site(&worktree);
    let mut processes = MockProcesses::new();
    let config = dunce::canonicalize(main.join(".git/config")).unwrap();
    processes
        .expect_run()
        .withf(move |request| {
            request
                .args
                .get(2)
                .and_then(|file| dunce::canonicalize(file).ok())
                == Some(config.clone())
        })
        .times(1)
        .return_once(|_| Ok(process_output("remote.origin.url https://example.com/repo")));

    assert_eq!(
        freeze(&site, &processes),
        format!("-e git+https://example.com/repo@{COMMIT}#egg=demo\n")
    );
}

#[test]
fn reads_shared_git_config_once_for_two_worktrees() {
    let directory = tempfile::tempdir().unwrap();
    let main = directory.path().join("main");
    let feature = directory.path().join("feature");
    let private = main.join(".git/worktrees/feature");
    let feature_commit = "123456789abcdef0123456789abcdef012345678";
    git_checkout(&main, COMMIT);
    fs::create_dir(&feature).unwrap();
    fs::create_dir_all(&private).unwrap();
    fs::write(
        feature.join(".git"),
        "gitdir: ../main/.git/worktrees/feature\n",
    )
    .unwrap();
    fs::write(private.join("HEAD"), feature_commit).unwrap();
    fs::write(private.join("commondir"), "../..\n").unwrap();

    let site = PackageSite::new();
    write_editable(&site, "alpha", &main);
    write_editable(&site, "beta", &feature);
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        &main,
        Ok(process_output("remote.origin.url upstream")),
    );

    assert_eq!(
        freeze(&site, &processes),
        format!(
            "-e git+{main_remote}@{COMMIT}#egg=alpha\n-e git+{feature_remote}@{feature_commit}#egg=beta\n",
            main_remote =
                url::Url::from_file_path(dunce::canonicalize(main).unwrap().join("upstream"))
                    .unwrap(),
            feature_remote =
                url::Url::from_file_path(dunce::canonicalize(feature).unwrap().join("upstream"))
                    .unwrap(),
        )
    );
}

#[rstest]
#[case::copied("table.ref\n", true)]
#[case::outside_the_store("../config\n", false)]
fn reads_reftable_heads_from_a_copy(#[case] tables: &str, #[case] resolved: bool) {
    let repository = tempfile::tempdir().unwrap();
    git_checkout(repository.path(), "ref: refs/heads/.invalid");
    let store = repository.path().join(".git/reftable");
    fs::create_dir(&store).unwrap();
    fs::write(store.join("tables.list"), tables).unwrap();
    fs::write(store.join("table.ref"), "table").unwrap();
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output("remote.origin.url https://example.com/repo")),
    );
    if resolved {
        processes
            .expect_run()
            .withf(|request| {
                let [flag, directory, rest @ ..] = request.args.as_slice() else {
                    return false;
                };
                let copy = Path::new(directory);
                flag == "--git-dir"
                    && rest == ["rev-parse", "HEAD"]
                    && fs::read_to_string(copy.join("reftable/table.ref")).unwrap() == "table"
                    && fs::read_to_string(copy.join("config"))
                        .unwrap()
                        .contains("refStorage = reftable")
            })
            .times(1)
            .return_once(|_| Ok(process_output(COMMIT)));
    }
    let expected = if resolved {
        format!("-e git+https://example.com/repo@{COMMIT}#egg=demo")
    } else {
        "# Editable git install with no remote (demo==1)".to_string()
    };

    assert!(freeze(&site, &processes).starts_with(&expected));
}

#[rstest]
#[case::missing_target("gitdir: missing", "# Editable git install with no remote (demo==1)")]
#[case::not_a_gitdir_file(
    "not a pointer",
    "# Editable install with no version control (demo==1)"
)]
fn reports_unreadable_git_files(#[case] content: &str, #[case] expected: &str) {
    let repository = tempfile::tempdir().unwrap();
    fs::write(repository.path().join(".git"), content).unwrap();
    let site = editable_site(repository.path());

    assert!(freeze(&site, &MockProcesses::new()).starts_with(expected));
}

#[cfg(unix)]
#[test]
fn skips_linked_git_markers_whether_or_not_their_target_exists() {
    let repository = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("missing"),
        repository.path().join(".git"),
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
fn reports_checkouts_without_config() {
    let repository = tempfile::tempdir().unwrap();
    git_checkout(repository.path(), COMMIT);
    fs::remove_file(repository.path().join(".git/config")).unwrap();
    let site = editable_site(repository.path());

    assert!(
        freeze(&site, &MockProcesses::new())
            .starts_with("# Editable git install with no remote (demo==1)")
    );
}

#[cfg(unix)]
#[test]
fn reads_remotes_outside_the_checkout() {
    let repository = tempfile::tempdir().unwrap();
    git_checkout(repository.path(), COMMIT);
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .withf(|request| {
            request.program == "git" && request.current_dir.as_deref() == Some(Path::new("/"))
        })
        .times(1)
        .return_once(|_| Ok(process_output("remote.origin.url https://example.com/repo")));

    assert_eq!(
        freeze(&site, &processes),
        format!("-e git+https://example.com/repo@{COMMIT}#egg=demo\n")
    );
}

#[cfg(unix)]
#[rstest]
#[case::head_to_a_branch(LinkedRef::HeadToBranch, true)]
#[case::branch_outside(LinkedRef::BranchOutside, false)]
#[case::refs_directory_outside(LinkedRef::RefsDirectoryOutside, false)]
fn follows_links_only_within_the_git_directory(#[case] link: LinkedRef, #[case] resolved: bool) {
    let repository = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(outside.path().join("heads")).unwrap();
    fs::write(outside.path().join("heads/main"), format!("{COMMIT}\n")).unwrap();
    git_checkout(repository.path(), "ref: refs/heads/main");
    let git_dir = repository.path().join(".git");
    match link {
        LinkedRef::HeadToBranch => {
            fs::create_dir_all(git_dir.join("refs/heads")).unwrap();
            fs::write(git_dir.join("refs/heads/main"), format!("{COMMIT}\n")).unwrap();
            fs::remove_file(git_dir.join("HEAD")).unwrap();
            std::os::unix::fs::symlink("refs/heads/main", git_dir.join("HEAD")).unwrap();
        }
        LinkedRef::BranchOutside => {
            fs::create_dir_all(git_dir.join("refs/heads")).unwrap();
            std::os::unix::fs::symlink(
                outside.path().join("heads/main"),
                git_dir.join("refs/heads/main"),
            )
            .unwrap();
        }
        LinkedRef::RefsDirectoryOutside => {
            std::os::unix::fs::symlink(outside.path(), git_dir.join("refs")).unwrap();
        }
    }
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output("remote.origin.url https://example.com/repo")),
    );
    let expected = if resolved {
        format!("-e git+https://example.com/repo@{COMMIT}#egg=demo")
    } else {
        "# Editable git install with no remote (demo==1)".to_string()
    };

    assert!(freeze(&site, &processes).starts_with(&expected));
}

#[cfg(unix)]
#[derive(Clone, Copy)]
enum LinkedRef {
    HeadToBranch,
    BranchOutside,
    RefsDirectoryOutside,
}

#[rstest]
#[case::absolute(GitRemote::Absolute, "git+file://", true)]
#[case::relative(GitRemote::Relative, "git+file://", true)]
#[case::missing_absolute(GitRemote::MissingAbsolute, "git+file://", true)]
#[case::missing_relative(GitRemote::Value("../missing"), "/../missing@", true)]
#[case::relative_colon(GitRemote::Value("missing/host:path"), "/missing/host:path@", true)]
#[case::host(GitRemote::Value("host:path"), "git+ssh://host/path", true)]
#[case::user(GitRemote::Value("user_name@host:path"), "git+ssh://host/path@", true)]
#[case::git_user(GitRemote::Value("git@host:path"), "git+ssh://git@host/path@", true)]
#[case::query(
    GitRemote::Value("https://host/path?region=west&format=git#overview"),
    &format!("git+https://host/path@{COMMIT}?region=west&format=git#egg=demo"),
    true
)]
#[case::query_fields(
    GitRemote::Value("https://host/path?region=west&egg=blue&subdirectory=lib"),
    &format!("git+https://host/path@{COMMIT}?region=west&%65gg=blue&%73ubdirectory=lib#egg=demo"),
    true
)]
#[case::file_punctuation(
    GitRemote::Value("file:///repo#one%3Ftwo"),
    &format!("git+file:///repo%2523one%253Ftwo@{COMMIT}#egg=demo"),
    true
)]
#[case::local_punctuation(
    GitRemote::Value("repo#one"),
    &format!("/repo%2523one@{COMMIT}#egg=demo"),
    true
)]
#[case::host_only(
    GitRemote::Value("https://host?region=west"),
    &format!("git+https://host/@{COMMIT}?region=west#egg=demo"),
    true
)]
#[case::ssh_punctuation(
    GitRemote::Value("ssh://git@host/repo#one?two"),
    "git+ssh://git@host/repo%23one%3Ftwo@",
    true
)]
#[case::scp_punctuation(
    GitRemote::Value("git@host:repo#one?two%"),
    "git+ssh://git@host/repo%23one%3Ftwo%25@",
    true
)]
#[case::credentials(
    GitRemote::Value("https://ci:token@host/path"),
    "git+https://host/path@",
    true
)]
#[case::environment_credentials(
    GitRemote::Value("https://${USER}:${TOKEN}@host/path"),
    "git+https://${USER}:${TOKEN}@host/path@",
    true
)]
#[case::empty_path(GitRemote::Value("host:"), "invalid URI", false)]
#[case::absolute_scp_path(GitRemote::Value("host:/path"), "invalid URI", false)]
#[case::colon_path(GitRemote::Value("host:path:tail"), "invalid URI", false)]
#[case::empty_host(GitRemote::Value(":path"), "invalid URI", false)]
#[case::empty_user(GitRemote::Value("@host:path"), "invalid URI", false)]
#[case::invalid_user(GitRemote::Value("bad-user@host:path"), "invalid URI", false)]
#[case::empty_hostname(GitRemote::Value("user@:path"), "invalid URI", false)]
fn normalizes_git_remotes(#[case] source: GitRemote, #[case] expected: &str, #[case] valid: bool) {
    let repository = tempfile::tempdir().unwrap();
    let remote = match source {
        GitRemote::Absolute => {
            let path = repository.path().join("absolute");
            fs::create_dir(&path).unwrap();
            path.to_string_lossy().into_owned()
        }
        GitRemote::Relative => {
            fs::create_dir(repository.path().join("relative")).unwrap();
            "relative".to_string()
        }
        GitRemote::MissingAbsolute => repository
            .path()
            .join("missing")
            .to_string_lossy()
            .into_owned(),
        GitRemote::Value(value) => value.to_string(),
    };
    git_checkout(repository.path(), COMMIT);
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output(format!("remote.upstream.url {remote}"))),
    );

    let frozen = freeze(&site, &processes);

    assert_eq!(
        (frozen.starts_with("-e "), frozen.contains(expected)),
        (valid, true)
    );
}

#[cfg(unix)]
#[rstest]
#[case::relative(false)]
#[case::absolute(true)]
fn freezes_legacy_git_remotes_without_expanding_relative_links(#[case] absolute: bool) {
    let repository = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let root = repository.path();
    git_checkout(root, COMMIT);
    fs::create_dir(root.join("demo-1.egg-info")).unwrap();
    fs::write(
        root.join("demo-1.egg-info/PKG-INFO"),
        "Name: demo\nVersion: 1\n",
    )
    .unwrap();
    let location = if absolute {
        root.to_str().unwrap()
    } else {
        root.file_name().unwrap().to_str().unwrap()
    };
    fs::write(root.join("demo.egg-link"), location).unwrap();
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        root,
        Ok(process_output("remote.origin.url upstream")),
    );

    let output = with_python(|python| {
        execute_with_runner(&processes, python, &["--path", location, "--freeze"], false)
    });
    let expected = if absolute {
        format!("-e git+file://{location}/upstream@{COMMIT}#egg=demo")
    } else {
        format!("-e {location}")
    };
    assert_eq!(stdout(&output).lines().last(), Some(expected.as_str()));
}

#[cfg(unix)]
#[rstest]
#[case::checkout("", true)]
#[case::subproject("project", false)]
fn keeps_the_recorded_path_for_relative_remotes(#[case] target: &str, #[case] pinned: bool) {
    let repository = tempfile::tempdir().unwrap();
    let project = repository.path().join(target);
    fs::create_dir_all(&project).unwrap();
    let parent = tempfile::tempdir().unwrap();
    let link = parent.path().join("checkout");
    std::os::unix::fs::symlink(project, &link).unwrap();
    git_checkout(repository.path(), COMMIT);
    let site = editable_site(&link);
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output("remote.origin.url upstream")),
    );

    let frozen = freeze(&site, &processes);
    let expected = if pinned {
        format!(
            "-e git+file://{}/upstream@{COMMIT}#egg=demo",
            link.display()
        )
    } else {
        format!("-e {}/", link.display())
    };
    assert_eq!(frozen.lines().last(), Some(expected.as_str()));
}

#[cfg(unix)]
#[test]
fn keeps_git_remote_links_unresolved() {
    let repository = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let link = repository.path().join("link");
    std::os::unix::fs::symlink(outside.path(), &link).unwrap();
    git_checkout(repository.path(), COMMIT);
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output(format!(
            "remote.origin.url {}",
            link.display()
        ))),
    );

    assert_eq!(
        freeze(&site, &processes),
        format!("-e git+file://{}@{COMMIT}#egg=demo\n", link.display())
    );
}

#[test]
fn omits_git_subdirectory_for_repository_project() {
    let repository = tempfile::tempdir().unwrap();
    fs::write(repository.path().join("pyproject.toml"), "").unwrap();
    git_checkout(repository.path(), COMMIT);
    let site = editable_site(repository.path());
    let mut processes = MockProcesses::new();
    expect_git_remotes(
        &mut processes,
        repository.path(),
        Ok(process_output("remote.origin.url https://example.com/repo")),
    );

    assert_eq!(
        freeze(&site, &processes),
        format!("-e git+https://example.com/repo@{COMMIT}#egg=demo\n")
    );
}

#[derive(Clone, Copy)]
enum GitRemote {
    Absolute,
    Relative,
    MissingAbsolute,
    Value(&'static str),
}
