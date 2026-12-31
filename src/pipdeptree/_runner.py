from __future__ import annotations

__lazy_modules__ = [
    "shutil",
    "sysconfig",
    "tempfile",
    f"{__spec__.parent}._rust",  # ty: ignore[missing-union-attribute]  # imported modules have a spec
]

import os
import shutil
import sys
import sysconfig
import tempfile
from typing import TYPE_CHECKING, Final

from ._rust import execute

if TYPE_CHECKING:
    from collections.abc import Sequence
    from typing import TextIO

# The text formats of https://graphviz.org/docs/outputs/; dot writes PostScript labels as Latin-1, so whether the output
# decodes as UTF-8 cannot tell a text format from an image.
_GRAPHVIZ_TEXT_FORMATS: Final[frozenset[str]] = frozenset({
    "canon",
    "cmap",
    "cmapx",
    "cmapx_np",
    "dot",
    "dot_json",
    "eps",
    "fig",
    "gv",
    "imap",
    "imap_np",
    "ismap",
    "json",
    "json0",
    "mp",
    "pic",
    "plain",
    "plain-ext",
    "pov",
    "ps",
    "ps2",
    "svg",
    "tk",
    "vdx",
    "vml",
    "vrml",
    "xdot",
    "xdot1.2",
    "xdot1.4",
    "xdot_json",
})


def main(args: Sequence[str] | None = None) -> int | None:
    # Return the CLI exit code; help and version requests exit after writing their output.
    argv = list(sys.argv[1:] if args is None else args)
    if not any(value == "--encoding" or value.startswith("--encoding=") for value in argv):
        argv[:0] = ["--encoding", sys.stdout.encoding or "utf-8"]
    color = "NO_COLOR" not in os.environ and (
        "FORCE_COLOR" in os.environ or (sys.stdout.isatty() and os.environ.get("TERM") != "dumb")
    )
    code, stdout, stderr, graphviz_format = execute(
        argv,
        color=color,
        terminal_width=shutil.get_terminal_size().columns if sys.stdout.isatty() else None,
    )
    _write(sys.stdout, stdout, graphviz_format=graphviz_format)
    if stderr:
        sys.stderr.write(stderr)
    if code == 0 and any(value in {"-h", "--help", "-v", "--version"} for value in argv):
        raise SystemExit(0)
    return code


def _write(stream: TextIO, value: bytes, *, graphviz_format: str | None) -> None:
    if not value:
        return
    is_redirected = not stream.isatty()
    base_format = (graphviz_format or "").partition(":")[0]
    is_graphviz_text = base_format in _GRAPHVIZ_TEXT_FORMATS
    preserve_output_bytes = is_redirected or is_graphviz_text
    try:
        text = value.decode()
    except UnicodeDecodeError:
        pass
    else:
        if (buffer := getattr(stream, "buffer", None)) is not None and preserve_output_bytes:
            try:
                text.encode(stream.encoding or "utf-8")
            except UnicodeEncodeError:
                pass
            else:
                # Redirected freeze, DOT, and document output must retain the renderer's UTF-8 bytes.
                buffer.write(value)
                return
        try:
            stream.write(text)
        except UnicodeEncodeError:
            stream.write(text.encode(stream.encoding, "backslashreplace").decode(stream.encoding))
        return
    if preserve_output_bytes:
        stream.buffer.write(value)
        return
    with tempfile.NamedTemporaryFile(suffix=f".{base_format}", delete=False) as temporary:
        temporary.write(value)
    sys.stderr.write(f"Binary output file written to: {temporary.name}\n")
    sys.stderr.write("Opening file with default application...\n")
    if not _open(temporary.name):
        sys.stderr.write("Could not open file with default application. Please open it manually.\n")


def _open(path: str) -> bool:
    # webbrowser looks up modules that only some platforms have: subprocess tries msvcrt on import, and on Python 3.11
    # open() copies a browser through copy, which tries org.python.core. sys.path holds the site-packages pipdeptree
    # runs from, so until open() returns resolve imports from the interpreter's own library alone, as the engine does
    # for its query. A build without the library as a directory, such as a frozen one, keeps the caller's path.
    caller_path = sys.path
    # sysconfig loads a _sysconfigdata module that PyPy lacks under its platform name, so ask it for the extension
    # module directory only once the path holds the library alone. CPython on Windows reports no DESTSHARED and keeps
    # extension modules in DLLs; PyPy builds them in and has neither.
    try:
        stdlib = os.path.dirname(os.__file__)  # ruff:ignore[os-path-dirname]  # pathlib probes for nt and _winapi.
        sys.path = [stdlib]
        extensions = sysconfig.get_config_var("DESTSHARED") or f"{sys.base_exec_prefix}{os.sep}DLLs"
    except (AttributeError, ImportError):
        sys.path = caller_path
    else:
        library = list(filter(os.path.isdir, (stdlib, extensions)))
        sys.path = library if stdlib in library else caller_path
    try:
        import webbrowser  # ruff:ignore[import-outside-top-level]  # Only the image path needs it.

        return webbrowser.open(path)
    finally:
        sys.path = caller_path


__all__ = [
    "main",
]
