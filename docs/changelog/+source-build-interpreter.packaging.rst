A source build now compiles the extension for the interpreter that installs it. PyO3 picked the activated virtualenv or
the ``python`` on ``PATH``, so when that differed the build succeeded and the import failed with a missing symbol.
