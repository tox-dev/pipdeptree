``from-index`` no longer reads a URL as a relative path. Before, a requirement such as
``https://example.com/demo-1.0.tar.gz`` was joined to the working directory, or to the directory of the requirements
file that listed it, so a directory tree spelled like the URL (``https:/example.com/demo-1.0.tar.gz/``) in a cloned
repository resolved as a local project and its build backend ran. The URL now fails with ``URL requirements are not
supported by the index resolver``, as ``name @ URL`` already did, on the command line, as a requirements file line and
after ``-e``, and the message leaves out a user name and password. A ``-r`` or ``-c`` line and a ``--requirements`` or
``--pyproject`` value given as a URL stop the command too, where they used to name a file spelled like the URL. A path
that starts with ``./`` still names such a directory.
