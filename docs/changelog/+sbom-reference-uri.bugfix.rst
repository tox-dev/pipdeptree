``-o cyclonedx-json`` now writes ``Project-URL``, ``Home-page`` and ``Download-URL`` values as RFC 3986 URIs, so the
SBOM passes CycloneDX validation: ``|``, ``[``, ``]``, ``^``, ``{``, ``}`` and backticks outside the host, and a second
``#``, are percent-encoded, as in ``https://example.org/?q=a%7Cb``. A value that still is not a URI after that, such as
``see: the docs`` or ``https://example.org/%zz``, is left out.
