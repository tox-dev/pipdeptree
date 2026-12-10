``from-index --requirements`` now follows a path through a symbolic link the way pip does. Errors and warnings name the
requirements file or local source by the path as written, such as ``current/extra.txt:1: invalid requirement``, instead
of the path the link points to. Relative ``-r``, ``-c`` and local source paths in a file reached through a link resolve
against the link's directory, and ``..`` in an include is applied to the written path before links are followed. A
missing include now names the file instead of printing only the operating system error.
