A top-level ``msvcrt.py`` or ``org`` module installed next to pipdeptree no longer runs inside it: the command line
imports ``webbrowser`` only to open a Graphviz image, and then from the interpreter's own library, and
``import pipdeptree`` no longer imports ``dataclasses``, which looks for ``org`` on Python 3.11.
