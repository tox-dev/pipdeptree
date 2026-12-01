from __future__ import annotations

import os
import shlex
import subprocess  # ruff:ignore[suspicious-subprocess-import]  # The query must run in a fresh interpreter.
import sys
import venv
from pathlib import Path
from typing import TYPE_CHECKING, Final

import pytest

if TYPE_CHECKING:
    from collections.abc import Callable, Sequence


@pytest.mark.parametrize("module", [pytest.param("json", id="json"), pytest.param("platform", id="platform")])
def test_query_ignores_module_in_working_directory(
    entry_point: Callable[[Sequence[str] | None], int | None],
    interpreter: Path,
    working_directory: Path,
    module: str,
) -> None:
    marker: Final[Path] = working_directory / "imported"
    (working_directory / f"{module}.py").write_text(f"open({str(marker)!r}, 'w').close()\n")

    code: Final[int | None] = entry_point(["--python", str(interpreter), "--freeze"])

    assert (code, marker.exists()) == (0, False)


def test_query_ignores_distribution_in_working_directory(
    entry_point: Callable[[Sequence[str] | None], int | None],
    interpreter: Path,
    working_directory: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    dist_info: Final[Path] = working_directory / "planted-1.dist-info"
    dist_info.mkdir()
    (dist_info / "METADATA").write_text("Name: planted\nVersion: 1\n")

    code: Final[int | None] = entry_point(["--python", str(interpreter), "--freeze"])

    assert (code, "planted" in capsys.readouterr().out) == (0, False)


@pytest.mark.skipif(sys.platform == "win32", reason="the shim is a shell script")
def test_query_runs_shim_in_root_directory(  # pragma: win32 no cover
    entry_point: Callable[[Sequence[str] | None], int | None],
    interpreter: Path,
    tmp_path: Path,
) -> None:
    shim: Final[Path] = tmp_path / "shim"
    shim.write_text(f'#!/bin/sh\npwd -P > "$0.cwd"\nexec {shlex.quote(str(interpreter))} "$@"\n')
    shim.chmod(0o755)

    code: Final[int | None] = entry_point(["--python", str(shim), "--freeze"])

    assert (code, shim.with_name("shim.cwd").read_text()) == (0, "/\n")


@pytest.mark.skipif(sys.platform == "win32", reason="the query starts in an empty directory")
def test_query_ignores_relative_search_path_below_root_directory(  # pragma: win32 no cover
    entry_point: Callable[[Sequence[str] | None], int | None],
    interpreter: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    dist_info: Final[Path] = tmp_path / "site" / "planted-1.dist-info"
    dist_info.mkdir(parents=True)
    (dist_info / "METADATA").write_text("Name: planted\nVersion: 1\n")
    monkeypatch.setenv("PYTHONPATH", str(dist_info.parent.relative_to(dist_info.anchor)))

    code: Final[int | None] = entry_point(["--python", str(interpreter), "--freeze"])

    assert (code, "planted" in capsys.readouterr().out) == (0, False)


def test_bare_interpreter_name_uses_path(
    entry_point: Callable[[Sequence[str] | None], int | None],
    interpreter: Path,
    working_directory: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    (working_directory / interpreter.name).touch()
    monkeypatch.setenv("PATH", str(interpreter.parent))

    assert entry_point(["--python", interpreter.name, "--freeze"]) == 0


_PYTHON: Final[str] = "python.exe" if sys.platform == "win32" else "python"


@pytest.mark.parametrize(
    ("variable", "scripts", "executable"),
    [
        pytest.param("VIRTUAL_ENV", "Scripts" if sys.platform == "win32" else "bin", _PYTHON, id="venv"),
        pytest.param("CONDA_PREFIX", "." if sys.platform == "win32" else "bin", _PYTHON, id="conda"),
    ],
)
def test_detection_ignores_empty_environment_variable(
    entry_point: Callable[[Sequence[str] | None], int | None],
    working_directory: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    variable: str,
    scripts: str,
    executable: str,
) -> None:
    (working_directory / scripts).mkdir(exist_ok=True)
    (working_directory / scripts / executable).write_text("")
    for name in ("VIRTUAL_ENV", "CONDA_PREFIX"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv(variable, "")

    code: Final[int | None] = entry_point(["--packages", "pipdeptree", "--depth", "0"])

    assert (code, capsys.readouterr().out.startswith("pipdeptree==")) == (0, True)


@pytest.mark.skipif(sys.platform == "win32", reason="the stand-in for Poetry is a shell script")
@pytest.mark.parametrize(
    ("arguments", "expected"),
    [
        pytest.param(["--packages", "pipdeptree", "--depth", "0"], 0, id="default"),
        pytest.param(["--python", "auto"], 1, id="auto"),
    ],
)
def test_detection_does_not_start_poetry(  # pragma: win32 no cover
    entry_point: Callable[[Sequence[str] | None], int | None],
    working_directory: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    arguments: list[str],
    expected: int,
) -> None:
    started: Final[Path] = tmp_path / "started"
    poetry: Final[Path] = tmp_path / "bin" / "poetry"
    poetry.parent.mkdir()
    poetry.write_text(f"#!/bin/sh\n: > {shlex.quote(str(started))}\n")
    poetry.chmod(0o755)
    (working_directory / "pyproject.toml").write_text("")
    for name in ("VIRTUAL_ENV", "CONDA_PREFIX"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("PATH", str(poetry.parent), prepend=os.pathsep)

    code: Final[int | None] = entry_point(arguments)

    assert (code, started.exists()) == (expected, False)


@pytest.mark.parametrize("module", [pytest.param("_json", id="json"), pytest.param("_wmi", id="platform")])
def test_query_ignores_optional_stdlib_module_on_path(tmp_path: Path, module: str) -> None:
    (tmp_path / "demo-1.dist-info").mkdir()
    (tmp_path / "demo-1.dist-info" / "METADATA").write_text("Name: demo\nVersion: 1\n")
    (tmp_path / f"{module}.py").write_text("open(__file__ + '.ran', 'w').close()\nraise ImportError\n")
    script: Final[str] = (
        f"import sys, pipdeptree\nsys.path[:] = [{str(tmp_path)!r}]\nprint(pipdeptree.render(), end='')"
    )

    result: Final[subprocess.CompletedProcess[str]] = subprocess.run(
        [sys.executable, "-c", script], capture_output=True, text=True, check=True
    )

    assert (result.stdout, (tmp_path / f"{module}.py.ran").exists()) == ("demo==1\n", False)


@pytest.fixture
def interpreter(tmp_path: Path) -> Path:
    venv.create(tmp_path / "venv", with_pip=False)
    return tmp_path / "venv" / ("Scripts" if sys.platform == "win32" else "bin") / Path(sys.executable).name


@pytest.fixture
def working_directory(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    directory: Final[Path] = tmp_path / "work"
    directory.mkdir()
    monkeypatch.chdir(directory)
    return directory
