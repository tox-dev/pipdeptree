The ``licenses`` row of a text or rich ``--summary`` now shows a license whose text could read as more than one entry,
such as ``MIT): 5, (GPL``, as one quoted entry with its real count, written as its key in ``--summary -o json``. A
license is quoted when it holds any non-ASCII character, when its parentheses do not pair up, or when it holds ``, (``,
a ``:`` after a ``)``, or a tab. The JSON output is unchanged.
