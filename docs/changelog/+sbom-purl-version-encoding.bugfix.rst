``-o cyclonedx-json`` now percent-encodes a package version in its purl and ``bom-ref`` as the purl standard requires,
so a local version or an epoch reads ``pkg:pypi/torch@2.5.1%2Bcu121`` or ``pkg:pypi/legacy@1%212.0`` instead of
keeping the ``+`` and ``!`` raw. The component ``version`` field is unchanged.
