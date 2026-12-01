Check every package ``name`` and ``version`` of a lock against the 255-byte limit before ``from-lock`` builds the first
requirement. Each dependency copies the locked version of the package it names, so a lock of about 150 KB whose first
package listed thousands of dependencies on a later package with an oversized version used about 1 GB of memory before
pipdeptree refused it.
