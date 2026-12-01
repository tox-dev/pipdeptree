``-o freeze`` no longer writes a pin that ends in an archive suffix such as ``.zip``, ``.whl`` or ``.tar.gz``. pip reads
such a line as the path of a local archive instead of a requirement, so a lock file or an installed distribution with
the version ``1.0.zip`` made ``pip install -r`` build the file ``demo===1.0.zip`` from the directory pip ran in, even
with ``--no-index``. Freeze now writes ``-`` for the ``.`` that starts the suffix, which pins the same release when the
version is valid.
