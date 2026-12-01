``--computed unique-deps-count``, ``unique-deps-names`` and ``unique-deps-size`` now find every package's exclusive
dependencies in one pass and keep them as ranges of a single ordering of the packages, instead of storing a set for
each package. A chain of 12,000 small distributions, under 500 KB of metadata, took 1.4 GB of memory to render as JSON;
it now takes 55 MB.
