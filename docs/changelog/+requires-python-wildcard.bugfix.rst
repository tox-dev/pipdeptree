``--summary`` now uses the lower bound of a ``==3.13.*`` style ``Requires-Python`` specifier when it computes
``min_requires_python``. Before, such a package was ignored, so the summary reported ``n/a`` or a floor below what the
installed packages require.
