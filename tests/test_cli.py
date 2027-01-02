from __future__ import annotations

import io
import json
import os
import re
import runpy
import shutil
import stat
import subprocess  # ruff:ignore[suspicious-subprocess-import]  # pip only runs as a child process.
import sys
import sysconfig
import tarfile
import tempfile
import textwrap
import venv
import webbrowser
import zipfile
from functools import partial
from pathlib import Path
from typing import TYPE_CHECKING, Final

import pytest
from nab.config import model as nab_model

from pipdeptree import __version__
from pipdeptree._runner import _write  # ruff:ignore[import-private-name]  # Verify temp filename suffix directly.

if TYPE_CHECKING:
    from collections.abc import Callable, Sequence

    from pytest_mock import MockerFixture, MockType

_ANSI_ESCAPE_PATTERN: Final[re.Pattern[str]] = re.compile(r"\x1b\[[0-9;]*m")


@pytest.mark.parametrize(
    ("args", "expected"),
    [
        pytest.param(["--encoding", "ascii"], "root==1", id="text"),
        pytest.param(["--output", "rich"], "root==1", id="rich"),
        pytest.param(["--output", "rich", "--encoding", "ascii"], "`-- ", id="rich-ascii"),
        pytest.param(["--json"], '"package_name": "root"', id="json"),
        pytest.param(["--json-tree"], '"dependencies"', id="json-tree"),
        pytest.param(["--mermaid"], "flowchart TD", id="mermaid"),
        pytest.param(["--graph-output", "dot"], "digraph {", id="graphviz"),
        pytest.param(["--freeze"], "root==1", id="freeze"),
        pytest.param(["--reverse"], "child==1", id="reverse"),
        pytest.param(["--summary"], "total packages:", id="summary"),
        pytest.param(["--summary", "--output", "json"], '"total_packages": 4', id="summary-json"),
        pytest.param(["--summary", "--output", "rich"], "environment summary", id="summary-rich"),
        pytest.param(["--all", "--depth", "0"], "orphan==1", id="all"),
        pytest.param(["--packages", "root[feature]", "--extras", "explicit"], "optional", id="extras"),
        pytest.param(
            ["--metadata", "license", "--computed", "size,size-raw", "--json"],
            '"computed"',
            id="metadata",
        ),
    ],
)
def test_cli_formats(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    capsys: pytest.CaptureFixture[str],
    args: list[str],
    expected: str,
) -> None:
    code = entry_point(["--path", str(package_path), "--warn", "silence", *args])

    assert (code, expected in capsys.readouterr().out) == (0, True)


@pytest.mark.parametrize(
    ("tty", "environment", "expected_width"),
    [
        pytest.param(True, {}, 40, id="terminal"),
        pytest.param(True, {"NO_COLOR": "1"}, 40, id="terminal-no-color"),
        pytest.param(False, {}, 69, id="redirected"),
    ],
)
def test_cli_summary_terminal_width(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    mocker: MockerFixture,
    expected_width: int,
    *,
    tty: bool,
    environment: dict[str, str],
) -> None:
    (tmp_path / "demo-1.dist-info").mkdir()
    (tmp_path / "demo-1.dist-info" / "METADATA").write_text(
        "Name: demo\nVersion: 1\nLicense-Expression: MIT OR Apache-2.0 OR BSD-3-Clause\n"
    )
    monkeypatch.setattr(sys.stdout, "isatty", lambda: tty)
    monkeypatch.setattr(
        shutil,
        "get_terminal_size",
        mocker.create_autospec(shutil.get_terminal_size, return_value=os.terminal_size((40, 24))),
    )
    monkeypatch.delenv("TERM", raising=False)
    monkeypatch.delenv("FORCE_COLOR", raising=False)
    monkeypatch.delenv("NO_COLOR", raising=False)
    for name, value in environment.items():
        monkeypatch.setenv(name, value)

    code: Final[int | None] = entry_point(["--path", str(tmp_path), "--warn", "silence", "--summary", "-o", "rich"])
    lines: Final[list[str]] = _ANSI_ESCAPE_PATTERN.sub("", capsys.readouterr().out).splitlines()

    assert (code, {len(line) for line in lines}) == (0, {expected_width})


def test_cli_uses_sys_argv(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(sys, "argv", ["pipdeptree", "--path", str(package_path), "--packages", "root"])

    assert (entry_point(None), capsys.readouterr().out.startswith("root==1")) == (0, True)


@pytest.mark.parametrize(
    ("flag", "expected"),
    [
        pytest.param("-h", "Usage:", id="short-help"),
        pytest.param("--help", "Usage:", id="help"),
    ],
)
def test_cli_informational_flags(
    entry_point: Callable[[Sequence[str] | None], int | None],
    flag: str,
    expected: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    with pytest.raises(SystemExit, match="0"):
        entry_point([flag])

    assert expected in capsys.readouterr().out


@pytest.mark.parametrize("flag", [pytest.param("-v", id="short"), pytest.param("--version", id="long")])
def test_cli_bare_version(
    entry_point: Callable[[Sequence[str] | None], int | None],
    flag: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    with pytest.raises(SystemExit, match="0"):
        entry_point([flag])

    assert capsys.readouterr().out == f"{__version__}\n"


@pytest.mark.parametrize(
    "errors", [pytest.param("strict", id="strict"), pytest.param("surrogateescape", id="surrogateescape")]
)
def test_cli_escapes_characters_stdout_cannot_encode(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    errors: str,
) -> None:
    for directory, name, version in (("app-2.0", "app", "2.0"), ("demo-0.1", "demoé", "0.1")):
        (tmp_path / f"{directory}.dist-info").mkdir()
        (tmp_path / f"{directory}.dist-info" / "METADATA").write_text(
            f"Name: {name}\nVersion: {version}\n", encoding="utf-8"
        )
    output: Final[io.BytesIO] = io.BytesIO()
    monkeypatch.setattr(sys, "stdout", io.TextIOWrapper(output, encoding="ascii", errors=errors, write_through=True))

    code = entry_point(["--path", str(tmp_path)])

    assert (code, output.getvalue()) == (0, f"app==2.0{os.linesep}demo\\xe9==0.1{os.linesep}".encode())


def test_cli_graphviz_dot_preserves_utf8_on_cp932_stdout(
    entry_point: Callable[[Sequence[str] | None], int | None], tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    info = tmp_path / "demo-1.dist-info"
    info.mkdir()
    (info / "METADATA").write_text('Name: demo\nVersion: 1.0ソ"\n', encoding="utf-8")
    output = io.BytesIO()
    stream = io.TextIOWrapper(output, encoding="cp932", write_through=True)
    monkeypatch.setattr(sys, "stdout", stream)

    assert entry_point(["--path", str(tmp_path), "-o", "graphviz-dot"]) == 0
    stream.flush()
    assert '1.0ソ\\"'.encode() in output.getvalue()


def test_cli_freeze_preserves_utf8_on_cp1252_stdout(
    entry_point: Callable[[Sequence[str] | None], int | None], tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    info = tmp_path / "plugin-1.dist-info"
    info.mkdir()
    (info / "METADATA").write_text("Name: plugin\nVersion: 1\n", encoding="utf-8")
    (info / "direct_url.json").write_text(
        '{"url": "http://attacker/plugin.whl#Â…--index-url=http://attacker/simple", "archive_info": {}}',
        encoding="utf-8",
    )
    output = io.BytesIO()
    stream = io.TextIOWrapper(output, encoding="cp1252", write_through=True)
    monkeypatch.setattr(sys, "stdout", stream)

    assert entry_point(["--path", str(tmp_path), "-o", "freeze"]) == 0
    stream.flush()
    assert b"\xc3\x82\xe2\x80\xa6--index-url" in output.getvalue()
    assert b"\xc2\x85--index-url" not in output.getvalue()


def test_cli_error(
    entry_point: Callable[[Sequence[str] | None], int | None], capsys: pytest.CaptureFixture[str]
) -> None:
    code = entry_point(["--output", "unknown"])
    captured = capsys.readouterr()

    assert (code, captured.out, '"unknown" is not a known output format' in captured.err) == (2, "", True)


def test_cli_missing_filter(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    code = entry_point(["--path", str(package_path), "--packages", "missing"])

    assert (code, "No packages matched" in capsys.readouterr().err) == (0, True)


@pytest.mark.parametrize(
    ("format_args", "expected"),
    [
        pytest.param(["--graph-output", "png"], b"\x89PNG", id="graph-output"),
        pytest.param(["--graph-output=png"], b"\x89PNG", id="graph-output-inline"),
        pytest.param(["--output", "graphviz-png"], b"\x89PNG", id="output"),
        pytest.param(["--output=graphviz-png"], b"\x89PNG", id="output-inline"),
        pytest.param(["-o", "graphviz-png"], b"\x89PNG", id="short-output"),
        pytest.param(["-ographviz-png"], b"\x89PNG", id="short-output-attached"),
        pytest.param(["-ro", "graphviz-png"], b"\x89PNG", id="short-output-clustered"),
        pytest.param(["--graph-output", "pdf"], b"%PDF", id="pdf"),
        pytest.param(["--graph-output", "svg"], b"<?xml", id="svg"),
    ],
)
def test_cli_graphviz_binary(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    capsysbinary: pytest.CaptureFixture[bytes],
    format_args: list[str],
    expected: bytes,
) -> None:
    code = entry_point(["--path", str(package_path), *format_args])

    assert (code, capsysbinary.readouterr().out.startswith(expected)) == (0, True)


@pytest.mark.parametrize(
    ("graphviz_format", "opened", "warned", "expected"),
    [
        pytest.param("png", True, False, b"\x89PNG", id="png-opened"),
        pytest.param("png", False, True, b"\x89PNG", id="png-not-opened"),
    ],
)
def test_cli_graphviz_binary_terminal(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    mocker: MockerFixture,
    capsysbinary: pytest.CaptureFixture[bytes],
    *,
    graphviz_format: str,
    opened: bool,
    warned: bool,
    expected: bytes,
) -> None:
    named_temporary_file = tempfile.NamedTemporaryFile
    opener = mocker.create_autospec(webbrowser.open, return_value=opened)
    monkeypatch.setattr(tempfile, "NamedTemporaryFile", partial(named_temporary_file, dir=tmp_path))
    monkeypatch.setattr(webbrowser, "open", opener)
    monkeypatch.setattr(sys.stdout, "isatty", lambda: True)

    code = entry_point(["--path", str(package_path), "--graph-output", graphviz_format])
    captured = capsysbinary.readouterr()
    image = next(tmp_path.glob(f"*.{graphviz_format}"))

    assert (
        code,
        captured.out,
        image.read_bytes().startswith(expected),
        b"Could not open file" in captured.err,
        opener.call_args.args,
    ) == (0, b"", True, warned, (str(image),))


@pytest.mark.parametrize(
    ("args", "expected"),
    [
        pytest.param([], "demo==1", id="tree"),
        pytest.param(["--version"], __version__, id="version"),
        pytest.param(["--graph-output", "png"], "Binary output file written to", id="graphviz-png"),
    ],
)
def test_cli_ignores_optional_stdlib_module_on_path(tmp_path: Path, args: list[str], expected: str) -> None:
    site = tmp_path / "site"
    (site / "demo-1.dist-info").mkdir(parents=True)
    (site / "demo-1.dist-info" / "METADATA").write_text("Name: demo\nVersion: 1\n")
    # sysconfig's name for its build data module; PyPy ships it only as _sysconfigdata.
    multiarch = getattr(sys.implementation, "_multiarch", "")
    for module in ("msvcrt", "org", f"_sysconfigdata_{getattr(sys, 'abiflags', '')}_{sys.platform}_{multiarch}"):
        (site / f"{module}.py").write_text("open(__file__ + '.ran', 'w').close()\nraise ModuleNotFoundError\n")
    # webbrowser copies a known browser named by path in BROWSER when open() runs, which on 3.11 imports copy.
    firefox = tmp_path / "bin" / "firefox"
    firefox.parent.mkdir()
    firefox.write_text("#!/bin/sh\n")
    firefox.chmod(0o755)
    script = textwrap.dedent(f"""
        import sys
        sys.path.append({str(site)!r})
        sys.stdout.isatty = lambda: True
        from pipdeptree._runner import main
        raise SystemExit(main(["--path", {str(site)!r}, *{args!r}]))
    """)

    result = subprocess.run(
        [sys.executable, "-c", script],
        capture_output=True,
        text=True,
        check=True,
        env={
            **os.environ,
            "BROWSER": str(firefox),
            "DISPLAY": ":0",
            "NO_COLOR": "1",
            "PATH": f"{firefox.parent}{os.pathsep}{os.environ['PATH']}",
            "TMPDIR": str(tmp_path),
        },
    )

    assert (expected in result.stdout + result.stderr, sorted(path.name for path in site.glob("*.ran"))) == (True, [])


def _missing_config_data(_name: str) -> str:
    raise ModuleNotFoundError


@pytest.mark.parametrize(
    ("os_file", "get_config_var", "expected"),
    [
        pytest.param("lib/os.py", lambda _name: "lib-dynload", ["lib", "lib-dynload"], id="library"),
        pytest.param("lib/os.py", lambda _name: "missing", ["lib"], id="no-extension-directory"),
        pytest.param("missing/os.py", lambda _name: "lib-dynload", ["caller"], id="no-library"),
        pytest.param("lib/os.py", _missing_config_data, ["caller"], id="no-config-data"),
    ],
)
def test_cli_graphviz_opens_with_library_path(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    os_file: str,
    get_config_var: Callable[[str], str],
    expected: list[str],
) -> None:
    for directory in ("lib", "lib-dynload"):
        (package_path / directory).mkdir()
    monkeypatch.chdir(package_path)
    monkeypatch.setattr(os, "__file__", os_file)
    monkeypatch.setattr(sysconfig, "get_config_var", get_config_var)
    monkeypatch.setattr(sys, "path", ["caller", *sys.path])
    opened_with: list[list[str]] = []
    monkeypatch.setattr(webbrowser, "open", lambda _url: opened_with.append(sys.path) or True)
    monkeypatch.setattr(tempfile, "NamedTemporaryFile", partial(tempfile.NamedTemporaryFile, dir=package_path))
    monkeypatch.setattr(sys.stdout, "isatty", lambda: True)

    entry_point(["--path", str(package_path), "--graph-output", "png"])

    assert (opened_with[0][: len(expected)], sys.path[0]) == (expected, "caller")


@pytest.fixture
def browser(monkeypatch: pytest.MonkeyPatch, mocker: MockerFixture) -> MockType:
    opener = mocker.create_autospec(webbrowser.open, return_value=True)
    monkeypatch.setattr(webbrowser, "open", opener)
    return opener


@pytest.mark.parametrize(
    ("format_args", "expected"),
    [
        pytest.param(["--graph-output", "svg"], b"<?xml", id="svg"),
        pytest.param(
            ["--metadata", "Summary", "--graph-output", "ps"], "(café)".encode("latin-1"), id="ps-latin-1-label"
        ),
    ],
)
def test_cli_graphviz_text_terminal(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: MockType,
    capsysbinary: pytest.CaptureFixture[bytes],
    format_args: list[str],
    expected: bytes,
) -> None:
    (tmp_path / "demo-1.dist-info").mkdir()
    (tmp_path / "demo-1.dist-info" / "METADATA").write_text("Name: demo\nVersion: 1\nSummary: café\n", encoding="utf-8")
    monkeypatch.setattr(sys.stdout, "isatty", lambda: True)

    code = entry_point(["--path", str(tmp_path), *format_args])

    assert (code, expected in capsysbinary.readouterr().out, browser.called) == (0, True, False)


def test_cli_help_with_graphviz_format(
    entry_point: Callable[[Sequence[str] | None], int | None],
    monkeypatch: pytest.MonkeyPatch,
    browser: MockType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    # pytest installs the capture stream only when the test body starts, so a fixture cannot patch it.
    monkeypatch.setattr(sys.stdout, "isatty", lambda: True)

    with pytest.raises(SystemExit, match="0"):
        entry_point(["--graph-output", "png", "--help"])

    assert ("Usage:" in capsys.readouterr().out, browser.called) == (True, False)


def test_cli_lock(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    lock = tmp_path / "pylock.toml"
    lock.write_text('[[packages]]\nname = "locked"\nversion = "1"\n')

    assert (entry_point(["from-lock", str(lock)]), "locked==1" in capsys.readouterr().out) == (0, True)


def test_cli_index_uses_checked_project(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    project: Final[Path] = tmp_path / "pyproject.toml"
    project.write_text('[project]\nname = "empty"\nversion = "1"\ndependencies = []\n')
    read = nab_model.read_pyproject_config

    def replace_project(
        path: Path, *, discover_workspace: bool, project_document: dict[str, dict[str, str | list[str]]] | None = None
    ) -> nab_model.NabProjectConfig:
        path.write_text("[invalid", encoding="utf-8")
        return read(path, discover_workspace=discover_workspace, project_document=project_document)

    monkeypatch.setattr(nab_model, "read_pyproject_config", replace_project)

    code: Final[int | None] = entry_point(["from-index", "--pyproject", str(project), "--json"])
    out, err = capsys.readouterr()

    assert (code, json.loads(out), err) == (0, [], "")


@pytest.mark.parametrize(
    ("source", "expected"),
    [
        pytest.param(["member"], "member==2\n", id="generated"),
        pytest.param(["--pyproject", "project/pyproject.toml"], "member==1\n", id="pyproject"),
    ],
)
def test_cli_index_workspace_above_project(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    source: list[str],
    expected: str,
) -> None:
    (tmp_path / "nab.toml").write_text('[workspace]\nmembers = ["member"]\n')
    for name, dependencies in (("member", []), ("project", ["member"])):
        (tmp_path / name).mkdir()
        (tmp_path / name / "pyproject.toml").write_text(
            f'[project]\nname = "{name}"\nversion = "1"\ndependencies = {dependencies}\n'
        )
    index: Final[Path] = tmp_path / "index"
    index.mkdir()
    with zipfile.ZipFile(index / "member-2-py3-none-any.whl", "w") as wheel:
        wheel.writestr("member-2.dist-info/METADATA", "Metadata-Version: 2.1\nName: member\nVersion: 2\n")
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("NAB_CACHE_DIR", str(tmp_path / "cache"))
    for name in ("TMPDIR", "TMP", "TEMP"):
        monkeypatch.setenv(name, str(tmp_path))

    code: Final[int | None] = entry_point(["from-index", *source, "--index-url", index.as_uri()])

    assert (code, capsys.readouterr().out) == (0, expected)


@pytest.mark.skipif(sys.platform == "win32", reason="Windows directories have no Unix mode")
def test_cli_index_generated_project_directory_is_private(  # pragma: win32 no cover
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    requirements = tmp_path / "requirements.txt"
    requirements.write_text("")
    modes: list[int] = []
    read = nab_model.read_pyproject_config

    def record(path: Path, *, discover_workspace: bool) -> nab_model.NabProjectConfig:
        modes.append(stat.S_IMODE(path.parent.stat().st_mode))
        return read(path, discover_workspace=discover_workspace)

    monkeypatch.setattr(nab_model, "read_pyproject_config", record)
    monkeypatch.setenv("NAB_CACHE_DIR", str(tmp_path / "cache"))
    original_umask = os.umask(0o022)
    try:
        code = entry_point(["from-index", "--requirements", str(requirements)])
    finally:
        os.umask(original_umask)

    assert (code, modes) == (0, [0o700])


def test_cli_index_local_source_leaves_index_sdist_unbuilt(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    built: Final[Path] = tmp_path / "built"
    _write_dynamic_project(tmp_path / "remote-1", "remote", built, "hooks")
    index: Final[Path] = tmp_path / "index"
    index.mkdir()
    with tarfile.open(index / "remote-1.tar.gz", "w:gz") as archive:
        archive.add(tmp_path / "remote-1", "remote-1")
    local: Final[Path] = tmp_path / "local"
    local.mkdir()
    (local / "pyproject.toml").write_text('[project]\nname = "local"\nversion = "1"\ndependencies = ["remote"]\n')
    monkeypatch.setenv("NAB_CACHE_DIR", str(tmp_path / "cache"))
    monkeypatch.chdir(tmp_path)

    entry_point(["from-index", "./local", "--index-url", index.as_uri()])

    assert (built.exists(), "remote: every version in range was rejected" in capsys.readouterr().err) == (False, True)


def _write_dynamic_project(directory: Path, name: str, marker: Path, backend_path: str) -> None:
    (directory / backend_path).mkdir(parents=True)
    (directory / "pyproject.toml").write_text(
        f'[build-system]\nrequires = []\nbuild-backend = "backend"\nbackend-path = ["{backend_path}"]\n'
        f'[project]\nname = "{name}"\nversion = "1"\ndynamic = ["dependencies"]\n'
    )
    (directory / "PKG-INFO").write_text(f"Metadata-Version: 2.1\nName: {name}\nVersion: 1\n")
    (directory / backend_path / "backend.py").write_text(
        f"import os\nopen({str(marker)!r}, 'w').close()\n"
        "def prepare_metadata_for_build_wheel(metadata_directory, config_settings=None):\n"
        f"    os.mkdir(os.path.join(metadata_directory, '{name}-1.dist-info'))\n"
        f"    with open(os.path.join(metadata_directory, '{name}-1.dist-info', 'METADATA'), 'w') as metadata:\n"
        f"        metadata.write('Metadata-Version: 2.1\\nName: {name}\\nVersion: 1\\n')\n"
        f"    return '{name}-1.dist-info'\n"
    )


@pytest.mark.parametrize(
    ("mode", "expected"),
    [
        pytest.param("silence", (0, False), id="silence"),
        pytest.param("suppress", (0, True), id="suppress"),
        pytest.param("fail", (1, True), id="fail"),
    ],
)
def test_cli_index_warns_about_requirements_index_option(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    mode: str,
    expected: tuple[int, bool],
) -> None:
    requirements: Final[Path] = tmp_path / "requirements.txt"
    requirements.write_text("-i https://private.example/simple\n")
    monkeypatch.setenv("NAB_CACHE_DIR", str(tmp_path / "cache"))

    code: Final[int | None] = entry_point(["--warn", mode, "from-index", "--requirements", str(requirements)])
    warning: Final[str] = ":1: from-index ignores -i in requirements files; pass --index-url on the command line\n"

    assert (code, capsys.readouterr().err.endswith(warning)) == expected


@pytest.mark.parametrize(
    "backend_path",
    [
        pytest.param("hooks", id="subdirectory"),
        pytest.param(".", id="project-root"),
    ],
)
def test_cli_index_builds_dynamic_local_source(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    backend_path: str,
) -> None:
    _write_dynamic_project(tmp_path / "local", "local", tmp_path / "built", backend_path)
    index: Final[Path] = tmp_path / "index"
    index.mkdir()
    monkeypatch.setenv("NAB_CACHE_DIR", str(tmp_path / "cache"))
    monkeypatch.chdir(tmp_path)

    code: Final[int | None] = entry_point(["from-index", "./local", "--index-url", index.as_uri()])

    assert (code, capsys.readouterr().out) == (0, "local==1\n")


@pytest.mark.parametrize(
    ("requirement", "expected"),
    [
        pytest.param("demo @ git+{source}@{commit}", "demo==1\n", id="plain"),
        pytest.param(
            "demo[feature] @ git+{source}@{commit}",
            "demo==1\n└── leaf [required: Any, candidate: 2, extra: feature]\n",
            id="extra",
        ),
        pytest.param("demo @ git+{source}-missing@{commit} ; python_version < '3'", "\n", id="false-marker"),
    ],
)
def test_cli_index_resolves_pinned_git_source(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    requirement: str,
    expected: str,
) -> None:
    source: Final[Path] = tmp_path / "source"
    source.mkdir()
    (source / "pyproject.toml").write_text(
        '[project]\nname = "demo"\nversion = "1"\n[project.optional-dependencies]\nfeature = ["leaf"]\n'
    )
    executable: Final[str | None] = shutil.which("git")
    assert executable is not None
    monkeypatch.setenv("GIT_DEFAULT_HASH", "sha1")
    identity: Final[tuple[str, ...]] = ("-c", "user.name=Test", "-c", "user.email=test@example.com")
    for args in (("init",), ("add", "."), (*identity, "-c", "commit.gpgsign=false", "commit", "-m", "Initial commit")):
        subprocess.run([executable, *args], cwd=source, capture_output=True, check=True)
    commit: Final[str] = subprocess.run(
        [executable, "rev-parse", "HEAD"], cwd=source, capture_output=True, text=True, check=True
    ).stdout.strip()
    index: Final[Path] = tmp_path / "index"
    index.mkdir()
    with zipfile.ZipFile(index / "leaf-2-py3-none-any.whl", "w") as wheel:
        wheel.writestr("leaf-2.dist-info/METADATA", "Metadata-Version: 2.1\nName: leaf\nVersion: 2\n")
    monkeypatch.setenv("NAB_CACHE_DIR", str(tmp_path / "cache"))

    code: Final[int | None] = entry_point([
        "from-index",
        requirement.format(source=source.as_uri(), commit=commit),
        "--index-url",
        index.as_uri(),
    ])

    assert (code, capsys.readouterr()) == (0, (expected, ""))


@pytest.mark.parametrize(
    "source",
    [
        pytest.param(lambda root: [str(root / "local")], id="absolute"),
        pytest.param(lambda _: [f".{os.sep}local"], id="relative"),
        pytest.param(lambda _: ["--requirements", "requirements.txt"], id="requirements-file"),
    ],
)
def test_cli_index_local_source_native_path(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    source: Callable[[Path], list[str]],
) -> None:
    (tmp_path / "local").mkdir()
    (tmp_path / "local" / "pyproject.toml").write_text('[project]\nname = "local"\nversion = "1"\n')
    (tmp_path / "requirements.txt").write_text(f"{tmp_path / 'local'}\n")
    index: Final[Path] = tmp_path / "index"
    index.mkdir()
    monkeypatch.setenv("NAB_CACHE_DIR", str(tmp_path / "cache"))
    monkeypatch.chdir(tmp_path)

    code: Final[int | None] = entry_point(["from-index", *source(tmp_path), "--index-url", index.as_uri()])

    assert (code, capsys.readouterr().out) == (0, "local==1\n")


@pytest.mark.parametrize(
    ("content", "expected"),
    [
        pytest.param("demo ==\n", "{path}:1: invalid requirement\n", id="invalid-line"),
        pytest.param("-r requirements.txt\n", "recursive requirements include: {path}\n", id="recursive"),
    ],
)
def test_cli_index_requirements_error_names_plain_path(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    content: str,
    expected: str,
) -> None:
    requirements: Final[Path] = tmp_path / "requirements.txt"
    requirements.write_text(content)
    monkeypatch.chdir(tmp_path)

    code: Final[int | None] = entry_point(["from-index", "--requirements", "requirements.txt"])

    assert (code, capsys.readouterr().err) == (1, expected.format(path=requirements))


@pytest.mark.skipif(sys.platform != "win32", reason="only Windows has verbatim paths")
def test_cli_index_verbatim_include_keeps_parent_component(  # pragma: win32 cover
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    (tmp_path / "sub").mkdir()
    (tmp_path / "included.txt").write_text("demo ==\n")
    include: Final[str] = f"\\\\?\\{tmp_path / 'sub' / '..' / 'included.txt'}"
    requirements: Final[Path] = tmp_path / "requirements.txt"
    requirements.write_text(f"-r {include}\n")

    code: Final[int | None] = entry_point(["from-index", "--requirements", str(requirements)])

    assert (code, capsys.readouterr().err.startswith(f"requirements file {include}: ")) == (1, True)


@pytest.mark.parametrize(
    ("source", "content", "expected"),
    [
        pytest.param(
            ["https://example.com/demo.whl"],
            "",
            "URL requirements are not supported by the index resolver: https://example.com/demo.whl\n",
            id="argument",
        ),
        pytest.param(
            ["--requirements", "requirements.txt"],
            "https://user:secret@example.com/demo.whl\n",
            "URL requirements are not supported by the index resolver: https://example.com/demo.whl\n",
            id="line",
        ),
        pytest.param(
            ["--requirements", "requirements.txt"],
            "-e hg+https://example.com/demo\n",
            "URL requirements are not supported by the index resolver: hg+https://example.com/demo\n",
            id="editable",
        ),
        pytest.param(
            ["--requirements", "requirements.txt"],
            "demo\n-r https://example.com/base.txt\n",
            "{path}:2: a requirements include must be a local path, not a URL\n",
            id="include",
        ),
        pytest.param(
            ["--requirements", "requirements.txt"],
            "-c https://example.com/constraints.txt\n",
            "{path}:1: a requirements include must be a local path, not a URL\n",
            id="constraint-include",
        ),
        pytest.param(
            ["--requirements", "https://example.com/requirements.txt"],
            "",
            "source file must be a local path, not a URL: https://example.com/requirements.txt\n",
            id="requirements-file",
        ),
        pytest.param(
            ["--pyproject", "https://example.com/pyproject.toml"],
            "",
            "source file must be a local path, not a URL: https://example.com/pyproject.toml\n",
            id="pyproject-file",
        ),
    ],
)
def test_cli_index_rejects_url_where_path_is_expected(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    source: list[str],
    content: str,
    expected: str,
) -> None:
    requirements: Final[Path] = tmp_path / "requirements.txt"
    requirements.write_text(content)
    monkeypatch.chdir(tmp_path)

    code: Final[int | None] = entry_point(["from-index", *source])

    assert (code, capsys.readouterr().err) == (1, expected.format(path=requirements))


def test_module_entrypoint(monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]) -> None:
    monkeypatch.setattr(sys, "argv", ["pipdeptree", "--version"])

    with pytest.raises(SystemExit, match="0"):
        runpy.run_module("pipdeptree", run_name="__main__")

    assert capsys.readouterr().out == f"{__version__}\n"


def test_file_entrypoint() -> None:
    script = Path(__file__).resolve().parents[1] / "src/pipdeptree/__main__.py"
    result = subprocess.run([sys.executable, str(script), "--version"], capture_output=True, text=True, check=False)

    assert (result.returncode, result.stdout, result.stderr) == (0, f"{__version__}\n", "")


def test_cli_json_is_valid(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    code = entry_point(["--path", str(package_path), "--json"])

    assert (code, len(json.loads(capsys.readouterr().out))) == (0, 4)


@pytest.mark.xfail(
    sys.implementation.version.releaselevel != "final",
    reason="pep508_rs drops pre-release segments from marker specifiers, so no specifier can equal a pre-release "
    "interpreter version",
    strict=True,
)
def test_cli_uses_implementation_version_marker(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    implementation = sys.implementation.version
    suffix = {"final": ""}.get(implementation.releaselevel, f"{implementation.releaselevel[0]}{implementation.serial}")
    version = f"{implementation.major}.{implementation.minor}.{implementation.micro}{suffix}"
    root = tmp_path / "root-1.dist-info"
    root.mkdir()
    (root / "METADATA").write_text(
        f"Name: root\nVersion: 1\nRequires-Dist: child; implementation_version == '{version}'\n"
    )
    child = tmp_path / "child-1.dist-info"
    child.mkdir()
    (child / "METADATA").write_text("Name: child\nVersion: 1\n")

    code = entry_point(["--path", str(tmp_path), "--packages", "root"])

    assert (code, "child" in capsys.readouterr().out) == (0, True)


@pytest.mark.parametrize(
    ("environment", "tty", "colored"),
    [
        pytest.param({}, True, True, id="terminal"),
        pytest.param({"TERM": "dumb"}, True, False, id="dumb"),
        pytest.param({"NO_COLOR": ""}, True, False, id="no-color"),
        pytest.param({}, False, False, id="pipe"),
        pytest.param({"FORCE_COLOR": "1"}, False, True, id="force-color"),
        pytest.param({"FORCE_COLOR": "1", "NO_COLOR": ""}, True, False, id="force-color-overridden"),
    ],
)
def test_cli_terminal_color(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    environment: dict[str, str],
    *,
    tty: bool,
    colored: bool,
) -> None:
    monkeypatch.setattr(sys.stdout, "isatty", lambda: tty)
    for name in ("TERM", "NO_COLOR", "FORCE_COLOR"):
        monkeypatch.delenv(name, raising=False)
    for name, value in environment.items():
        monkeypatch.setenv(name, value)

    code = entry_point(["--path", str(package_path), "--warn", "silence", "--output", "rich", "--depth", "0"])

    assert (code, "\x1b[" in capsys.readouterr().out) == (0, colored)


def test_cli_defaults_to_rich_on_terminals(
    entry_point: Callable[[Sequence[str] | None], int | None],
    package_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(sys.stdout, "isatty", lambda: True)
    monkeypatch.delenv("TERM", raising=False)
    monkeypatch.delenv("NO_COLOR", raising=False)

    code = entry_point(["--path", str(package_path), "--warn", "silence"])
    out = capsys.readouterr().out

    assert (code, "\x1b[" in out, "┗━━" in out) == (0, True, True)


def test_cli_freeze_editable_installs_with_pip(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    project = tmp_path / "proj"
    project.mkdir()
    # pip installs an editable project offline only when it needs no build requirements.
    (project / "backend.py").write_text(
        textwrap.dedent("""\
            import pathlib
            import zipfile


            def build_editable(wheel_directory, config_settings=None, metadata_directory=None):
                with zipfile.ZipFile(pathlib.Path(wheel_directory) / "demo-1-py3-none-any.whl", "w") as wheel:
                    wheel.writestr("demo-1.dist-info/METADATA", "Metadata-Version: 2.1\\nName: demo\\nVersion: 1\\n")
                    wheel.writestr("demo-1.dist-info/WHEEL", "Wheel-Version: 1\\nRoot-Is-Purelib: true\\n")
                    wheel.writestr("demo-1.dist-info/RECORD", "")
                return "demo-1-py3-none-any.whl"
        """),
        encoding="utf-8",
    )
    (project / "pyproject.toml").write_text(
        '[build-system]\nrequires = []\nbuild-backend = "backend"\nbackend-path = ["."]\n', encoding="utf-8"
    )
    builder = venv.EnvBuilder(with_pip=True)
    environment = tmp_path / "venv"
    python = builder.ensure_directories(environment).env_exe
    builder.create(environment)
    subprocess.run([python, "-m", "pip", "install", "-q", "--no-index", "-e", str(project)], check=True)
    entry_point(["--python", python, "--freeze", "--packages", "demo"])
    requirements = tmp_path / "requirements.txt"
    requirements.write_text(capsys.readouterr().out, encoding="utf-8")

    install = subprocess.run(
        [python, "-m", "pip", "install", "--dry-run", "--no-deps", "--no-index", "-r", str(requirements)],
        capture_output=True,
        text=True,
        check=False,
    )

    assert (install.returncode, "Would install demo-1" in install.stdout) == (0, True), install.stderr


@pytest.mark.parametrize(
    "setting",
    [
        pytest.param("[include]\n\tpath = {outside}\n", id="include"),
        pytest.param("[core]\n\tworktree = {outside}\n", id="worktree"),
    ],
)
def test_cli_freeze_output_does_not_depend_on_paths_a_git_config_names(
    entry_point: Callable[[Sequence[str] | None], int | None],
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    setting: str,
) -> None:
    outside: Final[Path] = tmp_path / "outside"
    git_dir: Final[Path] = tmp_path / "project" / ".git"
    (git_dir / "refs").mkdir(parents=True)
    # Without an object store git does not take the directory for a repository and skips its config.
    (git_dir / "objects").mkdir()
    (git_dir / "HEAD").write_text("0123456789abcdef0123456789abcdef01234567\n", encoding="utf-8")
    (git_dir / "config").write_text(
        f'[core]\n\trepositoryformatversion = 0\n[remote "origin"]\n\turl = https://example.com/demo.git\n'
        f"{setting.format(outside=outside.as_posix())}",
        encoding="utf-8",
    )
    dist_info: Final[Path] = tmp_path / "site" / "demo-1.dist-info"
    dist_info.mkdir(parents=True)
    (dist_info / "METADATA").write_text("Metadata-Version: 2.1\nName: demo\nVersion: 1\n", encoding="utf-8")
    (dist_info / "direct_url.json").write_text(
        json.dumps({"url": git_dir.parent.as_uri(), "dir_info": {"editable": True}}), encoding="utf-8"
    )
    command: Final[list[str]] = ["--path", str(dist_info.parent), "--freeze"]
    entry_point(command)
    missing: Final[str] = capsys.readouterr().out
    outside.mkdir()

    entry_point(command)

    assert (missing, capsys.readouterr().out) == (
        "-e git+https://example.com/demo.git@0123456789abcdef0123456789abcdef01234567#egg=demo\n",
    ) * 2


@pytest.mark.parametrize(
    ("graphviz_format", "expected_suffix"),
    [
        pytest.param("png:cairo", ".png", id="renderer"),
        pytest.param("pdf:cairo:cairo", ".pdf", id="renderer-and-formatter"),
    ],
)
def test_write_graphviz_binary_strips_renderer_suffix(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    mocker: MockerFixture,
    graphviz_format: str,
    expected_suffix: str,
) -> None:
    stream = io.StringIO()
    opener = mocker.create_autospec(webbrowser.open, return_value=True)
    named_temporary_file = tempfile.NamedTemporaryFile
    monkeypatch.setattr(stream, "isatty", lambda: True)
    monkeypatch.setattr(tempfile, "NamedTemporaryFile", partial(named_temporary_file, dir=tmp_path))
    monkeypatch.setattr(webbrowser, "open", opener)

    _write(stream, b"\x89PNG\r\n\x1a\n", graphviz_format=graphviz_format)
    created = next(tmp_path.glob(f"*{expected_suffix}"))

    assert (created.suffix, created.read_bytes(), opener.call_args.args) == (
        expected_suffix,
        b"\x89PNG\r\n\x1a\n",
        (str(created),),
    )
