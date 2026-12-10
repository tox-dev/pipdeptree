from __future__ import annotations

import os
import subprocess  # ruff:ignore[suspicious-subprocess-import]  # Peak RSS needs a child process.
import sys
from typing import TYPE_CHECKING

import pytest

if TYPE_CHECKING:
    from pathlib import Path


@pytest.mark.skipif(sys.platform != "linux", reason="ru_maxrss counts KiB only on Linux")
def test_egg_link_memory_ignores_hard_link_count(tmp_path: Path) -> None:  # pragma: win32 no cover
    hostile = _peak_rss_mib(tmp_path / "hostile", "")
    control = _peak_rss_mib(tmp_path / "control", "/srv/demo\n")

    assert hostile - control < 32


def _peak_rss_mib(root: Path, first_line: str) -> float:  # pragma: win32 no cover
    root.mkdir()
    egg_link = root / "0.egg-link"
    egg_link.write_text(first_line + "a" * (256 << 10))
    for index in range(1, 500):
        (root / f"{index}.egg-link").hardlink_to(egg_link)
    command = [sys.executable, "-m", "pipdeptree", "--path", str(root), "--warn", "silence"]
    process = subprocess.Popen(command, stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(process.pid, 0)
    # os.wait4 reaped the child behind Popen's back; without the exit code Popen warns that it still runs
    process.returncode = os.waitstatus_to_exitcode(status)
    assert process.returncode == 0
    return usage.ru_maxrss / 1024
