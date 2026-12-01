Stop ``--freeze`` from running ``svn`` in an editable install when a ``.svn`` directory there or above it holds a
non-empty ``wc.db-journal`` or ``wc.db-wal``, or a ``wc.db`` that is a symbolic link. ``svn`` opens that database for
writing and SQLite first finishes the transaction such a file describes; a rollback journal can name a file anywhere on
disk for SQLite to delete, so an installed distribution that shipped one made the scan delete a file of the user running
it. pipdeptree now reports such an install as having no remote.
