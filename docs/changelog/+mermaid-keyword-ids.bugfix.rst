``-o mermaid`` now renames the node id of a package whose name Mermaid would read as starting with a keyword, such as
``class-resolver``, ``end-user``, ``graph-notebook``, ``0end`` or ``href``. Before, one such package, installed or only
required, made the whole diagram fail to parse.
