Reject a ``Requires-Dist`` entry, or a ``from-index`` requirement, with more than 4096 bytes before its marker or with
more than 32 whitespace characters in a row after the ``@`` of a URL requirement before parsing it. The parser copies
the whole requirement once for each extra and, at each whitespace character of a URL, reads to the end of the run, so
one 200 KB entry such as ``dep @ x:`` followed by blanks and a letter took 37 seconds to parse, and twice the length
took four times as long. Installed metadata reports such an entry with the ``Invalid requirement found`` warning;
``from-index`` stops with an error.
``--summary`` likewise ignores a ``Requires-Python`` longer than 4096 bytes, whose 512 KB form took 16 seconds to rank.
