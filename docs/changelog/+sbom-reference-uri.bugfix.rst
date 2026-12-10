``-o cyclonedx-json`` now leaves out an external reference whose ``Project-URL``, ``Home-page`` or ``Download-URL``
value is not an RFC 3986 URI, such as ``see: the docs`` or ``https://example.org/a|b``, so the SBOM passes CycloneDX
validation.
