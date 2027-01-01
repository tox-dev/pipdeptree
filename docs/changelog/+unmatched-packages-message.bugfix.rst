Report a ``--packages`` pattern that matches no package with every output format, and exit with code 1 under
``--warn fail``. Before, ``json``, ``json-tree``, ``cyclonedx-json``, ``mermaid`` and the Graphviz formats wrote nothing
to stdout or stderr and exited with code 0.
