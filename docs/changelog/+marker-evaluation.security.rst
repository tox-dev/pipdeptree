Evaluate a ``Requires-Dist`` marker, a lock package ``marker`` or the marker of a ``from-index`` requirement one
comparison at a time instead of parsing it into a decision diagram. The limit of 1024 bytes and 16 ``extra``
comparisons did not bound that diagram, and ``from-index`` requirements had no limit: a 624-byte marker of ``in``
comparisons took 1.9 GB to parse, a 974-byte marker that parsed at once took 13 minutes to evaluate, and 2000 markers
within the limit took 1.9 GB together, because a parsed marker is never freed. pipdeptree now spends time and memory
proportional to the length of a marker. Two ``Requires-Dist`` entries for the same requirement now merge into one edge
only when their markers are written the same way; markers that are spelled differently but mean the same used to merge
too. ``from-index`` now hands a marker to the resolver as written, where it used to rewrite it, so the resolver
decides what every comparison means, and an invalid marker on the command line is reported as ``invalid marker:``
followed by the marker.
