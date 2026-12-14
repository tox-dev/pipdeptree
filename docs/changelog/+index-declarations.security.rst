Replace control characters other than tabs with U+FFFD in dependency declarations from ``from-index``. This keeps
package metadata from sending terminal controls through ``-o json`` and ``-o json-tree``.
