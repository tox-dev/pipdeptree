from __future__ import annotations

__lazy_modules__ = [
    "shutil",
    "tempfile",
    f"{__spec__.parent}._rust",  # ty: ignore[missing-union-attribute]  # imported modules have a spec
]

import os
import shutil
import sys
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
    is_graphviz_text = (graphviz_format or "").partition(":")[0] in _GRAPHVIZ_TEXT_FORMATS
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
    with tempfile.NamedTemporaryFile(suffix=f".{graphviz_format}", delete=False) as temporary:
        temporary.write(value)
    sys.stderr.write(f"Binary output file written to: {temporary.name}\n")
    sys.stderr.write("Opening file with default application...\n")
    if not _open(temporary.name):
        sys.stderr.write("Could not open file with default application. Please open it manually.\n")


def _open(path: str) -> bool:
    # subprocess, which webbrowser imports, tries msvcrt to detect Windows, and sys.path holds the site-packages
    # pipdeptree runs from. Import from the interpreter's own library alone, as the engine does for its query, so a
    # top-level msvcrt.py installed there does not run; CPython keeps extension modules in lib-dynload, on Windows in
    # DLLs beside the library.
    caller_path = sys.path
    library = os.path.dirname(os.__file__)  # ruff:ignore[os-path-dirname]  # pathlib probes for nt and _winapi.
    sys.path = [
        library,
        os.path.join(library, "../DLLs" if sys.platform == "win32" else "lib-dynload"),  # ruff:ignore[os-path-join]  # As above.
    ]
    try:
        import webbrowser  # ruff:ignore[import-outside-top-level]  # Only the image path needs it.
    finally:
        sys.path = caller_path
    return webbrowser.open(path)


__all__ = [
    "main",
]
