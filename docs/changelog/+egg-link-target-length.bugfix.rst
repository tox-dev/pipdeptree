Ignore an ``.egg-link`` file whose first line is longer than any path the platform allows (4096 bytes, or 32,767 UTF-16
units on Windows), as an unreadable one already is, so its package freezes as a version pin. Discovery kept the first
line of every ``.egg-link`` in memory until it finished, and hard links to one file with a long first line multiplied
that to hundreds of MiB.
