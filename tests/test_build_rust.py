from __future__ import annotations

import runpy
import subprocess  # ruff:ignore[suspicious-subprocess-import]  # The test replaces the Cargo call.
import sys
from pathlib import Path
from typing import TYPE_CHECKING, Final

import pytest

if TYPE_CHECKING:
    from pytest_mock import MockerFixture


@pytest.mark.parametrize(
    "preset",
    [
        pytest.param({}, id="unset"),
        pytest.param({"PYO3_PYTHON": "/elsewhere/python3"}, id="other-interpreter"),
    ],
)
def test_build_rust_targets_the_running_interpreter(
    monkeypatch: pytest.MonkeyPatch,
    mocker: MockerFixture,
    tmp_path: Path,
    preset: dict[str, str],
) -> None:
    monkeypatch.delenv("PYO3_PYTHON", raising=False)
    for name, value in preset.items():
        monkeypatch.setenv(name, value)
    monkeypatch.setattr(sys, "argv", ["build_rust.py", "cargo", ".", str(tmp_path / "out"), "lib.so", "", "d", "1"])
    cargo = mocker.patch("subprocess.run", autospec=True, return_value=subprocess.CompletedProcess([], 1))
    script: Final[Path] = Path(__file__).resolve().parents[1] / "tools/build_rust.py"

    with pytest.raises(RuntimeError, match="status 1"):
        runpy.run_path(str(script), run_name="__main__")

    assert cargo.call_args.kwargs["env"]["PYO3_PYTHON"] == sys.executable
