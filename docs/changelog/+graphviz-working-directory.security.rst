Run ``dot`` in an empty temporary directory for ``-o graphviz-<format>``, so that only what ``dot`` writes to its
standard output becomes pipdeptree's output. Before, ``dot`` started in the user's working directory, where
``graphviz-vrml`` makes it write a ``node<N>.png`` texture per package and follow symbolic links of those names: a
checkout that commits such links had a pipdeptree run inside it overwrite or create files outside the checkout.
