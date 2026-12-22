``from-index`` now resolves pinned git requirements such as ``name @ git+https://...@<sha>``. It asked Nab for an allowlist
policy without listing a repository, so every git requirement failed with ``UnsupportedVcsError``.
