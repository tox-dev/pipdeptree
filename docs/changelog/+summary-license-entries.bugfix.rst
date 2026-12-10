The ``licenses`` row of a text or rich ``--summary`` now shows a license whose text could read as more than one entry,
such as ``MIT): 5, (GPL``, as one quoted entry with its real count, written as its key in ``--summary -o json``. A
license is quoted when its parentheses do not pair up, when it holds ``, (``, a ``:`` after a ``)``, or whitespace other
than a plain space, or when non-ASCII text holds a comma, a colon or a non-ASCII punctuation mark or symbol. The JSON
output is unchanged.
