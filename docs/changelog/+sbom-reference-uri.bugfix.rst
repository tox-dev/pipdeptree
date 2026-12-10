``-o cyclonedx-json`` now writes ``Project-URL``, ``Home-page`` and ``Download-URL`` values as RFC 3986 URIs, so the
SBOM passes CycloneDX validation: ``|``, ``[``, ``]``, ``^``, ``{``, ``}``, ``\``, backticks, a second ``#`` and a
``%`` that starts no escape are percent-encoded outside the host, as in ``https://example.org/?q=a%7Cb`` or
``https://example.org/100%25``. A value that still is not a URI after that, such as ``see: the docs``, is left out.
