``from-lock`` now evaluates the rest of a marker that also tests ``dependency_groups`` or ``extras``. Before, it kept
the entry whatever the marker said, so ``"test" in dependency_groups and sys_platform == "win32"`` listed ``colorama``
on Linux.
