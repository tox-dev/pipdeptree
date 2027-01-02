``from-index`` now resolves git requirements pinned to a full commit, such as ``name[extra] @ git+https://...@<sha>``,
and applies their extras and marker. Every git requirement failed with ``UnsupportedVcsError``, because pipdeptree asked
Nab for an allowlist without listing a repository.
