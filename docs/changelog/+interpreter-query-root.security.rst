Query the ``--python`` interpreter, or the one auto-detected from an activated environment, from the root directory on
Unix instead of a fresh directory below the temporary directory. Its parent is the shared ``/tmp``, so with a relative
``PYTHONPATH`` entry such as ``..``, or a version-manager shim that reads its configuration from parent directories,
another local user's files in ``/tmp`` ran as the user. Relative and empty ``PYTHONPATH`` entries are no longer passed
to the query on Unix.
