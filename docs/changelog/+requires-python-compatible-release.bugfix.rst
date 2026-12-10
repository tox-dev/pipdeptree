``--summary`` now uses the lower bound of a ``~=`` ``Requires-Python`` specifier when it computes
``min_requires_python``. Before, a package declaring ``Requires-Python: ~=3.13`` was ignored, so the summary
reported ``n/a`` or a floor below what the installed packages require.
