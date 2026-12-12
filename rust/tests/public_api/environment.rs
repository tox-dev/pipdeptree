use std::fs;
use std::path::Path;

use _pipdeptree::{Application, ProcessError, ProcessOutput};
use pyo3::ffi::c_str;
use pyo3::prelude::PyModule;
use pyo3::types::PyAnyMethods as _;
use rstest::rstest;

use super::common::{
    MockProcesses, PackageSite, execute_with_python, execute_with_runner, process_output, stdout,
    with_python,
};

#[rstest]
#[case::absolute(false)]
#[case::bare_name(true)]
fn queries_selected_interpreters(#[case] bare_name: bool) {
    let site = PackageSite::new();
    site.write("demo-1.dist-info", "Name: demo\nVersion: 1\n");
    let interpreter = site.path().join("python");
    let selection = if bare_name {
        Path::new("python")
    } else {
        &interpreter
    };
    let mut processes = MockProcesses::new();
    let info = interpreter_info(
        &[site.path()],
        &interpreter,
        site.path(),
        site.path(),
        site.path(),
    );
    let program = selection.to_path_buf();
    processes
        .expect_run()
        .withf(move |request| request.program == program.as_os_str())
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        let output = Application::new(&processes).run(
            python,
            &["--python", selection.to_str().unwrap(), "--json"].map(ToString::to_string),
            false,
            true,
        );

        assert_eq!(
            (
                output.code,
                stdout(&output).contains("\"package_name\": \"demo\""),
                output.stderr.contains("(resolved python:"),
            ),
            (0, true, false)
        );
    });
}

#[cfg(unix)]
#[test]
fn queries_interpreters_from_root_directory() {
    let site = PackageSite::new();
    site.write("demo-1.dist-info", "Name: demo\nVersion: 1\n");
    let interpreter = site.path().join("python");
    let info = interpreter_info(
        &[site.path()],
        &interpreter,
        site.path(),
        site.path(),
        site.path(),
    );
    let mut processes = MockProcesses::new();
    // Any other directory has ancestors, and those of a temporary directory are shared.
    processes
        .expect_run()
        .withf(|request| request.current_dir.as_deref() == Some(Path::new("/")))
        .times(1)
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        let output = execute_with_runner(
            &processes,
            python,
            &["--python", interpreter.to_str().unwrap(), "--freeze"],
            false,
        );

        assert_eq!(
            (output.code, stdout(&output).contains("demo==1")),
            (0, true)
        );
    });
}

#[cfg(unix)]
#[test]
fn queries_interpreters_without_relative_search_paths() {
    use std::ffi::OsString;

    let site = PackageSite::new();
    site.write("demo-1.dist-info", "Name: demo\nVersion: 1\n");
    let interpreter = site.path().join("python");
    let info = interpreter_info(
        &[site.path()],
        &interpreter,
        site.path(),
        site.path(),
        site.path(),
    );
    let mut processes = MockProcesses::new();
    // A relative or empty entry would resolve against the root directory the child starts in.
    processes
        .expect_run()
        .withf(|request| {
            request.added_environment
                == [(OsString::from("PYTHONPATH"), OsString::from("/absolute"))]
        })
        .times(1)
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        temp_env::with_var("PYTHONPATH", Some("relative::/absolute"), || {
            let output = execute_with_runner(
                &processes,
                python,
                &["--python", interpreter.to_str().unwrap(), "--freeze"],
                false,
            );

            assert_eq!(
                (output.code, stdout(&output).contains("demo==1")),
                (0, true)
            );
        });
    });
}

#[cfg(unix)]
#[test]
fn queries_interpreters_reached_through_symlinks() {
    let site = PackageSite::new();
    site.write("demo-1.dist-info", "Name: demo\nVersion: 1\n");
    let interpreter = site.path().join("python");
    let info = interpreter_info(
        &[site.path()],
        &interpreter,
        site.path(),
        site.path(),
        site.path(),
    );
    let mut processes = MockProcesses::new();
    let program = interpreter.clone();
    processes
        .expect_run()
        .withf(move |request| request.program == program.as_os_str())
        .times(1)
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        let executable: String = python
            .import("sys")
            .unwrap()
            .getattr("executable")
            .unwrap()
            .extract()
            .unwrap();
        std::os::unix::fs::symlink(executable, &interpreter).unwrap();

        let output = execute_with_runner(
            &processes,
            python,
            &["--python", interpreter.to_str().unwrap(), "--json"],
            false,
        );

        assert_eq!(
            (
                output.code,
                stdout(&output).contains("\"package_name\": \"demo\""),
                output.stderr.as_str(),
            ),
            (0, true, "")
        );
    });
}

#[test]
fn reports_invalid_current_interpreter_data() {
    with_python(|python| {
        let json = PyModule::import(python, "json").unwrap();
        let original = json.getattr("dumps").unwrap().unbind();
        let invalid = python
            .eval(c_str!("lambda value: '{'"), None, None)
            .unwrap();
        json.setattr("dumps", invalid).unwrap();

        let output = execute_with_runner(
            &_pipdeptree::SystemProcessRunner,
            python,
            &[
                "--path",
                tempfile::tempdir().unwrap().path().to_str().unwrap(),
            ],
            false,
        );

        json.setattr("dumps", original).unwrap();
        assert_eq!(
            (output.code, output.stderr.contains("EOF while parsing")),
            (1, true)
        );
    });
}

#[rstest]
#[case::process(ProcessError::NotFound, "command not found")]
#[case::timeout(ProcessError::TimedOut, "command timed out")]
fn reports_interpreter_process_errors(#[case] error: ProcessError, #[case] expected: &str) {
    let directory = tempfile::tempdir().unwrap();
    let interpreter = directory.path().join("python");
    let mut processes = MockProcesses::new();
    processes.expect_run().return_once(move |_| Err(error));

    with_python(|python| {
        let output = execute_with_runner(
            &processes,
            python,
            &["--python", interpreter.to_str().unwrap()],
            false,
        );

        assert_eq!(
            (output.code, output.stderr),
            (
                1,
                format!("Failed to query custom interpreter: {expected}\n"),
            )
        );
    });
}

#[rstest]
#[case::status(
    Ok(ProcessOutput {
        success: false,
        stdout: Vec::new(),
        stderr: Vec::new(),
    }),
    "Failed to query custom interpreter\n"
)]
#[case::json(
    Ok(process_output("{")),
    "EOF while parsing an object at line 1 column 1\n"
)]
fn reports_invalid_interpreter_output(
    #[case] result: Result<ProcessOutput, ProcessError>,
    #[case] expected: &str,
) {
    let directory = tempfile::tempdir().unwrap();
    let interpreter = directory.path().join("python");
    let mut processes = MockProcesses::new();
    processes.expect_run().return_once(move |_| result);

    with_python(|python| {
        let output = execute_with_runner(
            &processes,
            python,
            &["--python", interpreter.to_str().unwrap()],
            false,
        );

        assert_eq!((output.code, output.stderr.as_str()), (1, expected));
    });
}

#[test]
fn reports_missing_automatic_environment() {
    let processes = MockProcesses::new();

    with_python(|python| {
        temp_env::with_vars(
            [
                ("VIRTUAL_ENV", None::<&str>),
                ("CONDA_PREFIX", None::<&str>),
            ],
            || {
                let output = execute_with_runner(&processes, python, &["--python", "auto"], false);

                assert_eq!(
                    (output.code, output.stderr.as_str()),
                    (1, "Unable to detect virtual environment.\n")
                );
            },
        );
    });
}

#[test]
fn ignores_environment_without_an_interpreter() {
    let directory = tempfile::tempdir().unwrap();
    let processes = MockProcesses::new();

    with_python(|python| {
        temp_env::with_vars(
            [
                ("VIRTUAL_ENV", Some(directory.path())),
                ("CONDA_PREFIX", None::<&Path>),
            ],
            || {
                let output = execute_with_runner(&processes, python, &["--python", "auto"], false);

                assert_eq!(
                    (output.code, output.stderr.as_str()),
                    (1, "Unable to detect virtual environment.\n")
                );
            },
        );
    });
}

#[rstest]
#[case::virtual_environment("VIRTUAL_ENV")]
#[case::conda("CONDA_PREFIX")]
fn ignores_empty_environment_variable(#[case] variable: &str) {
    let directory = tempfile::tempdir().unwrap();
    let planted = directory
        .path()
        .join(if cfg!(windows) && variable == "VIRTUAL_ENV" {
            "Scripts"
        } else if cfg!(unix) {
            "bin"
        } else {
            ""
        })
        .join(format!("python{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(planted.parent().unwrap()).unwrap();
    fs::write(&planted, "").unwrap();
    let processes = MockProcesses::new();

    with_python(|python| {
        temp_env::with_vars(
            [
                ("VIRTUAL_ENV", None::<&str>),
                ("CONDA_PREFIX", None::<&str>),
                (variable, Some("")),
            ],
            || {
                let current = std::env::current_dir().unwrap();
                std::env::set_current_dir(directory.path()).unwrap();
                let output = execute_with_runner(&processes, python, &["--python", "auto"], false);
                std::env::set_current_dir(current).unwrap();

                assert_eq!(
                    (output.code, output.stderr.as_str()),
                    (1, "Unable to detect virtual environment.\n")
                );
            },
        );
    });
}

#[cfg(unix)]
#[test]
fn uses_running_interpreter_when_it_is_the_activated_one() {
    let environment = tempfile::tempdir().unwrap();
    let processes = MockProcesses::new();

    with_python(|python| {
        let executable: String = python
            .import("sys")
            .unwrap()
            .getattr("executable")
            .unwrap()
            .extract()
            .unwrap();
        let bin = Path::new(&executable).parent().unwrap();
        std::os::unix::fs::symlink(bin, environment.path().join("bin")).unwrap();
        temp_env::with_vars(
            [
                ("VIRTUAL_ENV", Some(environment.path())),
                ("CONDA_PREFIX", None::<&Path>),
            ],
            || {
                let output = execute_with_runner(&processes, python, &["--python", "auto"], false);

                assert_eq!(output.code, 0);
            },
        );
    });
}

#[test]
fn detects_pypy_virtual_environments() {
    let site = PackageSite::new();
    site.write("demo-1.dist-info", "Name: demo\nVersion: 1\n");
    let executable = site
        .path()
        .join(if cfg!(windows) { "Scripts" } else { "bin" })
        .join(format!("pypy{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, "").unwrap();
    let info = interpreter_info(
        &[site.path()],
        &executable,
        site.path(),
        site.path(),
        site.path(),
    );
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .withf(move |request| request.program == executable.as_os_str())
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        temp_env::with_vars(
            [
                ("VIRTUAL_ENV", Some(site.path())),
                ("CONDA_PREFIX", None::<&Path>),
            ],
            || {
                let sys = python.import("sys").unwrap();
                let implementation = sys.getattr("implementation").unwrap();
                let original_name = implementation.getattr("name").unwrap();
                implementation.setattr("name", "pypy").unwrap();

                let output = execute_with_runner(&processes, python, &["--python", "auto"], false);

                implementation.setattr("name", original_name).unwrap();
                assert_eq!(
                    (
                        output.code,
                        stdout(&output).contains("demo==1"),
                        output.stderr.as_str(),
                    ),
                    (0, true, "")
                );
            },
        );
    });
}

#[rstest]
#[case::automatic_from_project_root(&["--python", "auto"], "", 1, "Unable to detect virtual environment.\n")]
#[case::automatic_from_subdirectory(&["--python", "auto"], "src", 1, "Unable to detect virtual environment.\n")]
#[case::default_from_project_root(&["--freeze", "--warn", "silence"], "", 0, "")]
fn starts_no_program_for_working_project(
    #[case] args: &[&str],
    #[case] subdirectory: &str,
    #[case] code: i32,
    #[case] stderr: &str,
) {
    let project = tempfile::tempdir().unwrap();
    fs::write(project.path().join("pyproject.toml"), "").unwrap();
    let working_directory = project.path().join(subdirectory);
    fs::create_dir_all(&working_directory).unwrap();
    let planted = project
        .path()
        .join(".venv")
        .join(if cfg!(windows) { "Scripts" } else { "bin" })
        .join(format!("python{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(planted.parent().unwrap()).unwrap();
    fs::write(&planted, "").unwrap();
    // Poetry runs the project's plugins and its in-project interpreter to answer, so the mock
    // allows no program at all: neither Poetry nor the planted interpreter may start.
    let processes = MockProcesses::new();

    with_python(|python| {
        temp_env::with_vars(
            [
                ("VIRTUAL_ENV", None::<&str>),
                ("CONDA_PREFIX", None::<&str>),
            ],
            || {
                let current = std::env::current_dir().unwrap();
                std::env::set_current_dir(&working_directory).unwrap();
                let output = execute_with_runner(&processes, python, args, false);
                std::env::set_current_dir(current).unwrap();

                assert_eq!((output.code, output.stderr.as_str()), (code, stderr));
            },
        );
    });
}

#[rstest]
#[case::virtual_environment("VIRTUAL_ENV")]
#[case::conda("CONDA_PREFIX")]
fn detects_environment_variables(#[case] variable: &str) {
    let site = PackageSite::new();
    site.write("demo-1.dist-info", "Name: demo\nVersion: 1\n");
    let executable = site
        .path()
        .join(if cfg!(windows) && variable == "VIRTUAL_ENV" {
            "Scripts"
        } else if cfg!(unix) {
            "bin"
        } else {
            ""
        })
        .join(format!("python{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, "").unwrap();
    let info = interpreter_info(
        &[site.path()],
        &executable,
        site.path(),
        site.path(),
        site.path(),
    );
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .withf(move |request| request.program == executable.as_os_str())
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        temp_env::with_vars(
            [
                ("VIRTUAL_ENV", None::<&Path>),
                ("CONDA_PREFIX", None::<&Path>),
                (variable, Some(site.path())),
            ],
            || {
                let output = Application::new(&processes).run(
                    python,
                    &["--python", "auto", "--json"].map(ToString::to_string),
                    false,
                    true,
                );

                assert_eq!(
                    (
                        output.code,
                        stdout(&output).contains("\"package_name\": \"demo\""),
                        output.stderr.contains("(resolved python:"),
                    ),
                    (0, true, true)
                );
            },
        );
    });
}

#[test]
fn accepts_development_interpreter_versions() {
    let site = PackageSite::new();
    site.write(
        "demo-1.dist-info",
        "Name: demo\nVersion: 1\nRequires-Dist: child; python_full_version >= '3.13.5'\n",
    );
    site.write("child-1.dist-info", "Name: child\nVersion: 1\n");
    let interpreter = site.path().join("python");
    let mut info = serde_json::from_slice::<serde_json::Value>(&interpreter_info(
        &[site.path()],
        &interpreter,
        site.path(),
        site.path(),
        site.path(),
    ))
    .unwrap();
    info["marker"]["python_full_version"] = "3.13.5+".into();
    info["marker"]["python_version"] = "3.13".into();
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .return_once(move |_| Ok(process_output(serde_json::to_vec(&info).unwrap())));

    with_python(|python| {
        let output = execute_with_runner(
            &processes,
            python,
            &[
                "--python",
                interpreter.to_str().unwrap(),
                "--encoding",
                "ascii",
            ],
            false,
        );

        assert_eq!(
            (output.code, stdout(&output), output.stderr.as_str()),
            (0, "demo==1\n  - child [required: Any, installed: 1]\n", "")
        );
    });
}

#[test]
fn rejects_invalid_marker_environment() {
    let site = PackageSite::new();
    let interpreter = site.path().join("python");
    let mut info = serde_json::from_slice::<serde_json::Value>(&interpreter_info(
        &[site.path()],
        &interpreter,
        site.path(),
        site.path(),
        site.path(),
    ))
    .unwrap();
    info["marker"]["python_version"] = "invalid".into();
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .return_once(move |_| Ok(process_output(serde_json::to_vec(&info).unwrap())));

    with_python(|python| {
        let output = execute_with_runner(
            &processes,
            python,
            &["--python", interpreter.to_str().unwrap()],
            false,
        );

        assert_eq!(
            (
                output.code,
                output.stderr.contains(
                    "Failed to read the interpreter version markers \
                     (implementation_version=3.14.0, python_full_version=3.14.0, \
                     python_version=invalid)"
                ),
            ),
            (1, true)
        );
    });
}

#[rstest]
#[case::local("--local-only", "local", "base")]
#[case::user("--user-only", "user", "local")]
fn filters_interpreter_paths(#[case] flag: &str, #[case] included: &str, #[case] excluded: &str) {
    let directory = tempfile::tempdir().unwrap();
    let local = directory.path().join("local");
    let base = directory.path().join("base");
    let user = directory.path().join("user");
    for (path, name) in [(&local, "local"), (&base, "base"), (&user, "user")] {
        fs::create_dir(path).unwrap();
        write_package(path, name);
    }
    let interpreter = directory.path().join("python");
    let info = interpreter_info(
        &[local.as_path(), base.as_path(), user.as_path()],
        &interpreter,
        &local,
        &base,
        &user,
    );
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        let output = execute_with_runner(
            &processes,
            python,
            &["--python", interpreter.to_str().unwrap(), flag, "--freeze"],
            false,
        );

        assert_eq!(
            (
                stdout(&output).contains(&format!("{included}==1")),
                stdout(&output).contains(&format!("{excluded}==1")),
            ),
            (true, false)
        );
    });
}

#[test]
fn filters_non_venv_interpreter_paths() {
    let directory = tempfile::tempdir().unwrap();
    let local = directory.path().join("local");
    let user = directory.path().join("user");
    for (path, name) in [(&local, "local"), (&user, "user")] {
        fs::create_dir(path).unwrap();
        write_package(path, name);
    }
    let interpreter = directory.path().join("python");
    let info = interpreter_info(
        &[local.as_path(), user.as_path()],
        &interpreter,
        &local,
        &local,
        &user,
    );
    let mut processes = MockProcesses::new();
    processes
        .expect_run()
        .return_once(move |_| Ok(process_output(info)));

    with_python(|python| {
        let output = execute_with_runner(
            &processes,
            python,
            &[
                "--python",
                interpreter.to_str().unwrap(),
                "--local-only",
                "--freeze",
            ],
            false,
        );

        assert_eq!(
            (
                stdout(&output).contains("local==1"),
                stdout(&output).contains("user==1"),
            ),
            (true, false)
        );
    });
}

fn write_package(path: &Path, name: &str) {
    let metadata = path.join(format!("{name}-1.dist-info"));
    fs::create_dir(metadata).unwrap();
    fs::write(
        path.join(format!("{name}-1.dist-info/METADATA")),
        format!("Name: {name}\nVersion: 1\n"),
    )
    .unwrap();
}

fn interpreter_info(
    paths: &[&Path],
    executable: &Path,
    prefix: &Path,
    base_prefix: &Path,
    user_site: &Path,
) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "paths": paths,
        "executable": executable,
        "prefix": prefix,
        "base_prefix": base_prefix,
        "user_site": user_site,
        "marker": {
            "implementation_name": "cpython",
            "implementation_version": "3.14.0",
            "os_name": "posix",
            "platform_machine": "arm64",
            "platform_python_implementation": "CPython",
            "platform_release": "1",
            "platform_system": "Darwin",
            "platform_version": "1",
            "python_full_version": "3.14.0",
            "python_version": "3.14",
            "sys_platform": "darwin",
        },
    }))
    .unwrap()
}

#[rstest]
#[case::json("json")]
#[case::platform("platform")]
fn query_ignores_modules_in_working_directory(#[case] module: &str) {
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("imported");
    fs::write(
        directory.path().join(format!("{module}.py")),
        format!("open({:?}, 'w').close()\n", marker.to_str().unwrap()),
    )
    .unwrap();

    let output = freeze_from(directory.path());

    assert_eq!((output.code, marker.exists()), (0, false));
}

fn freeze_from(working_directory: &Path) -> _pipdeptree::Execution {
    with_python(|python| {
        let executable: String = python
            .import("sys")
            .unwrap()
            .getattr("executable")
            .unwrap()
            .extract()
            .unwrap();
        let environment = tempfile::tempdir().unwrap();
        assert!(
            std::process::Command::new(executable)
                .args(["-m", "venv", "--without-pip"])
                .arg(environment.path())
                .status()
                .unwrap()
                .success()
        );
        let interpreter = environment
            .path()
            .join(if cfg!(windows) { "Scripts" } else { "bin" })
            .join(format!("python{}", std::env::consts::EXE_SUFFIX));
        let current = std::env::current_dir().unwrap();
        std::env::set_current_dir(working_directory).unwrap();
        let output = execute_with_python(
            python,
            &["--python", interpreter.to_str().unwrap(), "--freeze"],
        );
        std::env::set_current_dir(current).unwrap();
        output
    })
}

#[rstest]
#[case::empty(0, false, false, &[], "installed==1\n")]
#[case::notebook(1, false, false, &[], "installed==1\n")]
#[case::absolute(0, true, false, &[], "installed==1\n")]
#[case::later_absolute(1, true, false, &[], "checkout==1\ninstalled==1\n")]
#[case::explicit_absolute(0, true, true, &[], "checkout==1\ninstalled==1\n")]
#[case::explicit_empty(0, false, true, &[], "checkout==1\ninstalled==1\n")]
#[case::path_option(0, false, false, &["--path", "."], "checkout==1\n")]
fn current_interpreter_skips_implicit_working_directory(
    #[case] position: usize,
    #[case] absolute: bool,
    #[case] explicit: bool,
    #[case] args: &[&str],
    #[case] expected: &str,
) {
    let environment = PackageSite::new();
    environment.write("installed-1.dist-info", "Name: installed\nVersion: 1\n");
    with_python(|python| {
        let current = std::env::current_dir().unwrap();
        let metadata = tempfile::Builder::new()
            .prefix("checkout-")
            .suffix(".dist-info")
            .tempdir_in(&current)
            .unwrap();
        fs::write(
            metadata.path().join("METADATA"),
            "Name: checkout\nVersion: 1\n",
        )
        .unwrap();
        let current = current.to_str().unwrap();
        let cwd_entry = if absolute { current } else { "" };
        let mut entries = vec![environment.path().to_str().unwrap()];
        entries.insert(position, cwd_entry);
        if explicit {
            entries.push(cwd_entry);
        }
        let sys = python.import("sys").unwrap();
        let paths = sys.getattr("path").unwrap();
        sys.setattr("path", entries).unwrap();

        let mut options = vec!["--freeze", "--warn", "silence"];
        options.extend_from_slice(args);
        let output = execute_with_python(python, &options);

        sys.setattr("path", paths).unwrap();
        assert_eq!(
            (output.code, stdout(&output), output.stderr.as_str()),
            (0, expected, "")
        );
    });
}

#[test]
fn query_ignores_distributions_in_working_directory() {
    let directory = tempfile::tempdir().unwrap();
    write_package(directory.path(), "planted");

    let output = freeze_from(directory.path());

    assert_eq!(
        (output.code, stdout(&output).contains("planted")),
        (0, false)
    );
}
