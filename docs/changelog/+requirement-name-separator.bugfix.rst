pipdeptree no longer panics with a ``PanicException`` traceback on a requirement whose project name ends in ``.``, ``-`` or ``_``
before its extras, specifier or URL, such as ``broken_[feature]``; it reports the requirement as invalid, as it already
did for a bare ``broken_``.
