``-o cyclonedx-json`` no longer parses its own output back into memory to add empty ``dependsOn`` arrays. With
``--computed unique-deps-names``, a chain of 2,000 packages writes 214 MB of SBOM; rendering it now peaks at 0.9 GB
instead of 1.6 GB, with the same output.
