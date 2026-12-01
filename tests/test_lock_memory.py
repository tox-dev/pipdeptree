from __future__ import annotations

import os
import subprocess  # ruff:ignore[suspicious-subprocess-import]  # Peak RSS needs a child process.
import sys
from typing import TYPE_CHECKING

import pytest

if TYPE_CHECKING:
    from pathlib import Path


@pytest.mark.skipif(sys.platform != "linux", reason="ru_maxrss counts KiB only on Linux")
def test_lock_memory_ignores_dependencies_on_oversized_version(tmp_path: Path) -> None:  # pragma: win32 no cover
    dependencies = ",".join(['{name="long"}'] * 2_000)
    requiring = f'[[packages]]\nname="root"\nversion="1"\ndependencies=[{dependencies}]\n'
    oversized = f'[[packages]]\nname="long"\nversion="{"1" * 50_000}"\ndependencies=[{{name="long"}}]\n'

    hostile = _peak_rss_mib(tmp_path / "hostile.toml", requiring + oversized)
    control = _peak_rss_mib(tmp_path / "control.toml", oversized + requiring)

    assert hostile - control < 32


def _peak_rss_mib(lock: Path, content: str) -> float:  # pragma: win32 no cover
    lock.write_text(content, encoding="utf-8")
    command = [sys.executable, "-m", "pipdeptree", "from-lock", str(lock)]
    process = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    _, status, usage = os.wait4(process.pid, 0)
    # os.wait4 reaped the child behind Popen's back; without the exit code Popen warns that it still runs
    process.returncode = os.waitstatus_to_exitcode(status)
    assert process.stderr is not None
    with process.stderr:
        assert (process.returncode, process.stderr.read()) == (1, b"package 'version' is longer than 255 bytes\n")
    return usage.ru_maxrss / 1024
