Stop ``from-index`` with an error when a resolved package depends on a name that is not a project name, as ``from-lock``
already does. The resolver accepts a requirement on a name that ends in an underscore, such as ``helper_``, and an index
serving such a pair of packages ended the run in a ``PanicException`` traceback.
