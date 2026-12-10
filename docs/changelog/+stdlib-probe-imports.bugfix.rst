A top-level ``msvcrt.py`` or ``org`` module installed next to pipdeptree no longer runs inside it: the command line
uses ``webbrowser`` only to open a Graphviz image, and resolves its imports from the interpreter's own library while it
does, and ``import pipdeptree`` no longer imports ``dataclasses``, which looks for ``org`` on Python 3.11.
