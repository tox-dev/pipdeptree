A package that requests an extra of itself, as ``dask[dataframe]`` does, no longer counts as its own dependent.
``--computed unique-deps-count``, ``unique-deps-names`` and ``unique-deps-size`` now include it and its dependencies,
``--exclude-dependencies`` now hides it with the last package that needs it, and ``--summary`` counts it as a direct
dependency when no other package requires it.
