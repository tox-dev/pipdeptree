The ``text``, ``rich``, ``freeze`` and ``json-tree`` trees now list the dependencies an extra adds when a package requests
that extra of itself, as ``dask[complete]`` does, instead of leaving them out of the output. With ``--depth``, a
dependency cycle that closes on the last level shown no longer expands its package a second time further down.
