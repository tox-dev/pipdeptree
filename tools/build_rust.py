"""Meson delegates dependency resolution and compilation to Cargo."""

from __future__ import annotations

import os
import shutil
import subprocess  # ruff:ignore[suspicious-subprocess-import]  # Meson supplies the Cargo executable.
import sys
from pathlib import Path


def _main() -> None:
    cargo, source, destination, artifact, features, depfile, version = sys.argv[1:]
    output = Path(destination)
    # A caller that points CARGO_TARGET_DIR somewhere shared keeps the dependency graph compiled between builds
    target = Path(os.environ.get("CARGO_TARGET_DIR", output.parent / "cargo-target"))
    environment = {
        **os.environ,
        "CARGO_TARGET_DIR": str(target),
        "PIPDEPTREE_VERSION": version,
        # Meson runs this script with the interpreter it builds for; PyO3 would pick the virtualenv or PATH python.
        "PYO3_PYTHON": sys.executable,
    }
    command = [
        cargo,
        "build",
        "--manifest-path",
        str(Path(source) / "Cargo.toml"),
        "--release",
        "--locked",
        "--no-default-features",
        "--features",
        features,
    ]
    code = subprocess.run(command, env=environment, check=False).returncode  # ruff:ignore[subprocess-without-shell-equals-true]  # Meson supplies Cargo.
    if code != 0:
        msg = f"Cargo exited with status {code}"
        raise RuntimeError(msg)
    built = _artifact(target, artifact)
    shutil.copyfile(built, output)
    # Rewrite Cargo's dep-info so Meson tracks the Rust sources without enumerating them.
    sources = built.with_suffix(".d").read_text(encoding="utf-8").partition(": ")[2]
    Path(depfile).write_text(f"{output}: {sources}", encoding="utf-8")


def _artifact(target: Path, name: str) -> Path:
    matches = list(target.glob(f"**/release/{name}"))
    if len(matches) != 1:
        msg = f"expected one Cargo artifact named {name}, found {len(matches)}"
        raise RuntimeError(msg)
    return matches[0]


if __name__ == "__main__":
    _main()


__all__ = []
