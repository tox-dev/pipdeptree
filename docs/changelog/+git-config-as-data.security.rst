Stop ``--freeze`` from running git inside an editable install's checkout. git applied the checkout's own config first,
so an ``[include] path`` or ``core.worktree`` in a scanned tree's ``.git/config`` made the output differ depending on
whether a file or directory outside the tree existed, which disclosed it to anyone who could read the output. pipdeptree
now finds the ``.git`` itself, reads ``HEAD`` and its refs as files, and runs git only outside the checkout: to parse the
remotes from the config file, and for a reftable repository to resolve ``HEAD`` from a copy of its ref tables. A
``core.worktree`` setting no longer moves the repository root.
