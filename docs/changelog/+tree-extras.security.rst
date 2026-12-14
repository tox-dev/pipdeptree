List shared dependencies once per top-level package in ``text``, ``rich``, ``freeze`` and ``json-tree``. Different
requests for extras could repeat the same dependencies until pipdeptree ran out of memory.
