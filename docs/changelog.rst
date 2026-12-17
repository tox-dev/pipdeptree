###########
 Changelog
###########

.. towncrier-draft-entries:: Unreleased

.. towncrier release notes start

.. _release-4-2-24:

*********************
 4.2.24 (2026-12-17)
*********************

.. _release-4-2-24-fixed:

Fixed
-----

- ``from-index --requirements`` now ends a comment line at its line break, as pip does. A comment ending in a backslash,
  such as ``# wheels live in C:\wheels\``, used to hide the requirement on the next line (:pr:`1003`) by
  :user:`pacocartones` and :user:`gaborbernat`.

.. _release-4-2-24-packaging:

Packaging
---------

- Source distributions again record the release commit, so wheels built from source can include it in their software
  bill of materials (:pr:`1007`) by :user:`gaborbernat`.

.. _release-4-2-23:

*********************
 4.2.23 (2026-12-15)
*********************

.. _release-4-2-23-packaging:

Packaging
---------

- Editable installs no longer need the software bill of materials (SBOM) generator. For wheel or source builds without
  build isolation, install the ``build`` dependency group to include ``python-sbom>=0.6`` (:pr:`1006`) by
  :user:`gaborbernat`.

.. _release-4-2-22:

*********************
 4.2.22 (2026-12-14)
*********************

.. _release-4-2-22-fixed:

Fixed
-----

- ``--summary`` now counts ``Requires-Python: ==3.13.*`` as a lower bound of ``3.13``. It ignored the wildcard and could
  report a lower version or ``n/a`` (:pr:`1001`) by :user:`pacocartones` and :user:`gaborbernat`.

.. _release-4-2-22-security:

Security
--------

- A linked dist-info directory can no longer extend package size calculations to a parent of the installation prefix
  (:pr:`996`) by :user:`gaborbernat`.
- Escape percent signs and Unicode line and paragraph separators in Mermaid labels so package text cannot add directives
  or edges to the diagram (:pr:`992`) by :user:`gaborbernat`.
- Freeze falls back to the editable path when a Git transport prefix, an extra slash or a Mercurial URL list would leave
  credentials in the output (:pr:`989`) by :user:`gaborbernat`.
- Freeze keeps symbolic links in the recorded checkout path when it expands a relative Git remote, so the output no
  longer reveals the target directory (:pr:`988`) by :user:`gaborbernat`.
- Keep character references in package text literal in Graphviz labels. This stops ``dot`` from turning printable text
  into terminal control characters in formats such as ``graphviz-plain`` and ``graphviz-svg`` (:pr:`990`) by
  :user:`gaborbernat`.
- List shared dependencies once per top-level package in ``text``, ``rich``, ``freeze`` and ``json-tree``. Different
  requests for extras could repeat the same dependencies until pipdeptree ran out of memory (:pr:`1000`) by
  :user:`gaborbernat`.
- Package sizes skip ``RECORD`` paths that climb outside the installation prefix. Legacy editable detection compares
  ``.egg-link`` paths without looking up their targets. Both lookups could reveal whether other directories existed
  (:pr:`999`) by :user:`gaborbernat`.
- Replace control characters other than tabs with U+FFFD in dependency declarations from ``from-index``. This keeps
  package metadata from sending terminal controls through ``-o json`` and ``-o json-tree`` (:pr:`998`) by
  :user:`gaborbernat`.
- Use the editable path for lightweight Bazaar checkouts so ``--freeze`` does not contact the remote branch (:pr:`997`)
  by :user:`gaborbernat`.
- Use the editable path in ``--freeze`` output when ``.hg/dirstate`` is a symbolic link so Mercurial cannot read the
  linked file (:pr:`995`) by :user:`gaborbernat`.
- When freezing editable installs, ignore symbolic links named ``.hg``, ``.svn`` or ``.bzr`` so the output cannot reveal
  whether their targets exist (:pr:`993`) by :user:`gaborbernat`.
- ``from-index`` strips credentials from index URLs with IPv6 zone identifiers and from errors about unnamed or unpinned
  Git requirements and unsupported URLs (:pr:`991`) by :user:`gaborbernat`.
- ``from-lock`` rejects a symbolic link as the lock file. Its errors could reveal whether the target existed and, for
  some inputs, how many bytes it contained (:pr:`994`) by :user:`gaborbernat`.

.. _release-4-2-21:

*********************
 4.2.21 (2026-12-13)
*********************

.. _release-4-2-21-fixed:

Fixed
-----

- Resolve a local project once even when multiple inputs name it. If any reference is editable, the project is editable
  (:pr:`977`) by :user:`gaborbernat`.
- Show the first three ignored index options in requirements files and count any additional options in one warning
  (:pr:`976`) by :user:`gaborbernat`.
- Reuse fully expanded shared dependency subtrees in text, rich, and freeze output with ``--depth``. If the limit cuts a
  cycle short, a later visit with more levels available can still show the missing branches (:pr:`980`) by
  :user:`gaborbernat`.
- With a single ``--pyproject`` input, ``from-index`` now uses the contents pipdeptree checked even if another process
  replaces the file before Nab resolves its dependencies (:pr:`987`) by :user:`gaborbernat`.
- Freeze keeps the checkout commit in editable VCS requirements when a remote includes a query or a Mercurial branch
  selector (:pr:`981`) by :user:`gaborbernat`.
- Freeze keeps the next requirement on its own line when a direct URL or subdirectory ends in a backslash (:pr:`978`) by
  :user:`gaborbernat`.
- Notebook summaries keep dollar signs in license names as text when MathJax typesets the output (:pr:`974`) by
  :user:`gaborbernat`.
- Running ``python -m pipdeptree`` or calling ``render()`` from the Python prompt or an IPython notebook skips package
  metadata in the working directory unless it is also on an explicit search path (:pr:`983`) by :user:`gaborbernat`.
- Text and rich trees quote top-level package names that start with a character other than an ASCII letter or digit.
  This keeps leading tree symbols in package names distinct from dependency branches (:pr:`973`) by :user:`gaborbernat`.
- When a RECORD lists a symbolic link more than once, package size calculations now resolve it once and count each row
  (:pr:`975`) by :user:`gaborbernat`.
- When pipdeptree reads requirements, project metadata or a lock file, it requires a regular file and stops if the
  contents exceed the reported size (:pr:`986`) by :user:`gaborbernat`.
- When several package entries point to the same metadata path, discovery reads its headers once (:pr:`982`) by
  :user:`gaborbernat`.
- ``from-index`` reports malformed project TOML by line and column, escapes control characters in quoted paths and URLs,
  and marks each line of a resolver warning with ``|`` (:pr:`979`) by :user:`gaborbernat`.

.. _release-4-2-21-performance:

Performance
-----------

- Reuse the resolved path when a requirements file includes the same path again (:pr:`977`) by :user:`gaborbernat`.
- When freezing editables from the same directory outside a repository, look for a checkout once (:pr:`985`) by
  :user:`gaborbernat`.
- Read a shared Git configuration once when freezing editables from linked worktrees (:pr:`984`) by :user:`gaborbernat`.

.. _release-4-2-20:

*********************
 4.2.20 (2026-12-11)
*********************

.. _release-4-2-20-fixed:

Fixed
-----

- A top-level ``msvcrt.py`` or ``org`` module installed next to pipdeptree no longer runs inside it: the command line
  uses ``webbrowser`` only to open a Graphviz image, and resolves its imports from the interpreter's own library while
  it does, and ``import pipdeptree`` no longer imports ``dataclasses``, which looks for ``org`` on Python 3.11
  (:pr:`952`) by :user:`gaborbernat`.
- Ignore an ``.egg-link`` file whose first line is longer than any path the platform allows (4096 bytes, or 32,767
  UTF-16 units on Windows), as an unreadable one already is, so its package freezes as a version pin. Discovery kept the
  first line of every ``.egg-link`` in memory until it finished, and hard links to one file with a long first line
  multiplied that to hundreds of MiB (:pr:`950`) by :user:`gaborbernat`.
- Report dependencies whose project name ends in a separator as invalid, including when extras, a version specifier or a
  URL follow the name. Previously, a requirement such as ``broken_[feature]`` could stop pipdeptree with a traceback
  (:pr:`955`) by :user:`levox00` and :user:`gaborbernat`.
- The ``licenses`` row of a text or rich ``--summary`` now shows a license whose text could read as more than one entry,
  such as ``MIT): 5, (GPL``, as one quoted entry with its real count, written as its key in ``--summary -o json``. A
  license is quoted when it holds any non-ASCII character, when its parentheses do not pair up, or when it holds ``,
  (``, a ``:`` after a ``)``, or a tab. The JSON output is unchanged (:pr:`946`) by :user:`gaborbernat`.
- The ``text``, ``rich``, ``freeze`` and ``json-tree`` trees now list the dependencies an extra adds when a package
  requests that extra of itself, as ``dask[complete]`` does, instead of leaving them out of the output. With
  ``--depth``, a dependency cycle that closes on the last level shown no longer expands its package a second time
  further down. A package whose extras request each other in a chain now nests one level per extra, so a chain of more
  than 200 such extras stops with the 200-level error, as a chain of more than 200 packages does; ``--output json``
  still renders it (:pr:`951`) by :user:`gaborbernat`.
- ``--summary`` now uses the lower bound of a ``~=`` ``Requires-Python`` specifier when it computes
  ``min_requires_python``. Before, a package declaring ``Requires-Python: ~=3.13`` was ignored, so the summary reported
  ``n/a`` or a floor below what the installed packages require (:pr:`953`) by :user:`levox00`.
- ``-o cyclonedx-json`` now writes ``Project-URL``, ``Home-page`` and ``Download-URL`` values as RFC 3986 URIs, so the
  SBOM passes CycloneDX validation: ``|``, ``[``, ``]``, ``^``, ``{``, ``}``, ``\``, backticks, a second ``#`` and a
  ``%`` that starts no escape are percent-encoded outside the host, as in ``https://example.org/?q=a%7Cb`` or
  ``https://example.org/100%25``. A value that still is not a URI after that, such as ``see: the docs``, is left out
  (:pr:`947`) by :user:`gaborbernat`.
- ``-o mermaid`` now renames the node id of a package whose name Mermaid would read as starting with a keyword, such as
  ``class-resolver``, ``end-user``, ``graph-notebook``, ``0end`` or ``href``. Before, one such package, installed or
  only required, made the whole diagram fail to parse (:pr:`948`) by :user:`gaborbernat`.
- ``from-index --requirements`` now follows a path through a symbolic link the way pip does. Errors and warnings name
  the requirements file or local source by the path as written, such as ``current/extra.txt:1: invalid requirement``,
  instead of the path the link points to. Relative ``-r``, ``-c`` and local source paths in a file reached through a
  link resolve against the link's directory, and ``..`` in an include is applied to the written path before links are
  followed. A missing include now names the file instead of printing only the operating system error (:pr:`949`) by
  :user:`gaborbernat`.

.. _release-4-2-19:

*********************
 4.2.19 (2026-12-09)
*********************

.. _release-4-2-19-fixed:

Fixed
-----

- ``-o cyclonedx-json`` now percent-encodes versions in purls and ``bom-ref``, as the purl standard requires:
  ``pkg:pypi/torch@2.5.1%2Bcu121`` instead of ``pkg:pypi/torch@2.5.1+cu121`` (:pr:`942`) by :user:`vinilpolepalli`,
  Vinil Polepalli and :user:`gaborbernat`.

.. _release-4-2-19-security:

Security
--------

- Stop ``--freeze`` from running git inside an editable install's checkout. git applied the checkout's own config first,
  so an ``[include] path`` or ``core.worktree`` in a scanned tree's ``.git/config`` made the output differ depending on
  whether a file or directory outside the tree existed, which disclosed it to anyone who could read the output.
  pipdeptree now finds the ``.git`` itself, reads ``HEAD`` and its refs as files, and runs git only outside the
  checkout: to parse the remotes from the config file, and for a reftable repository to resolve ``HEAD`` from a copy of
  its ref tables. A ``core.worktree`` setting no longer moves the repository root (:pr:`941`) by :user:`gaborbernat`.

.. _release-4-2-18:

*********************
 4.2.18 (2026-12-02)
*********************

No significant changes.

.. _release-4-2-17:

*********************
 4.2.17 (2026-12-01)
*********************

.. _release-4-2-17-fixed:

Fixed
-----

- Preserve text and notebook display metadata when copying or pickling the string returned by ``pipdeptree.render()``
  (:pr:`917`) by :user:`mayankdhingra02`.
- Stop ``from-index`` with an error when a resolved package depends on a name that is not a project name, as
  ``from-lock`` already does. The resolver accepts a requirement on a name that ends in an underscore, such as
  ``helper_``, and an index serving such a pair of packages ended the run in a ``PanicException`` traceback (:pr:`935`)
  by :user:`gaborbernat`.
- ``-o cyclonedx-json`` no longer parses its own output back into memory to add empty ``dependsOn`` arrays. With
  ``--computed unique-deps-names``, a chain of 2,000 packages writes 214 MB of SBOM; rendering it now peaks at 0.9 GB
  instead of 1.6 GB, with the same output (:pr:`939`) by :user:`gaborbernat`.
- ``from-index`` no longer reads a URL as a relative path. Before, a requirement such as
  ``https://example.com/demo-1.0.tar.gz`` was joined to the working directory, or to the directory of the requirements
  file that listed it, so a directory tree spelled like the URL (``https:/example.com/demo-1.0.tar.gz/``) in a cloned
  repository resolved as a local project and its build backend ran. The URL now fails with ``URL requirements are not
  supported by the index resolver``, as ``name @ URL`` already did, on the command line, as a requirements file line and
  after ``-e``, and the message leaves out a user name and password. A ``-r`` or ``-c`` line and a ``--requirements`` or
  ``--pyproject`` value given as a URL stop the command too, where they used to name a file spelled like the URL. A path
  that starts with ``./`` still names such a directory (:pr:`937`) by :user:`gaborbernat`.

.. _release-4-2-17-security:

Security
--------

- Check every package ``name`` and ``version`` of a lock against the 255-byte limit before ``from-lock`` builds the
  first requirement. Each dependency copies the locked version of the package it names, so a lock of about 150 KB whose
  first package listed thousands of dependencies on a later package with an oversized version used about 1 GB of memory
  before pipdeptree refused it (:pr:`928`) by :user:`gaborbernat`.
- Create the temporary directory for a generated ``from-index`` project with owner-only permissions on Unix. This
  protects requirements, local paths and index URLs from other local accounts while resolution runs and if a terminated
  process leaves the directory behind (:pr:`919`) by :user:`kemzeb`.
- Drop the repeated ``Project-URL``, ``Home-page`` and ``Download-URL`` values of a package in linear time when writing
  ``cyclonedx-json``. pipdeptree compared each URL with every one it had already collected for the package, so a 1 MB
  ``METADATA`` with 55,000 ``Project-URL`` headers took 4.4 seconds of CPU, four times as long for each doubling
  (:pr:`931`) by :user:`gaborbernat`.
- Evaluate a ``Requires-Dist`` marker, a lock package ``marker`` or the marker of a ``from-index`` requirement one
  comparison at a time instead of parsing it into a decision diagram. The limit of 1024 bytes and 16 ``extra``
  comparisons did not bound that diagram, and ``from-index`` requirements had no limit: a 624-byte marker of ``in``
  comparisons took 1.9 GB to parse, a 974-byte marker that parsed at once took 13 minutes to evaluate, and 2000 markers
  within the limit took 1.9 GB together, because a parsed marker is never freed. pipdeptree now spends time and memory
  proportional to the length of a marker. Two ``Requires-Dist`` entries for the same requirement now merge into one edge
  only when their markers are written the same way; markers that are spelled differently but mean the same used to merge
  too. ``from-index`` now hands a marker to the resolver as written, where it used to rewrite it, so the resolver
  decides what every comparison means, and an invalid marker on the command line is reported as ``invalid marker:``
  followed by the marker (:pr:`927`) by :user:`gaborbernat`.
- Key the graph's tables of package and extra names with a randomly seeded hash. They used an unseeded one, so whoever
  wrote a lock file or ``METADATA`` could pick names that all fall into one bucket, and every lookup walked them all: a
  1 MB ``METADATA`` declaring 16,000 such extras made ``--extras active`` take 4.8 seconds instead of 0.13 (:pr:`930`)
  by :user:`gaborbernat`.
- Preserve the renderer's UTF-8 bytes in redirected CLI output. Legacy stdout encodings could previously alter escaped
  Graphviz DOT labels or split ``-o freeze`` URLs into extra requirements-file options (:pr:`918`) by :user:`kemzeb`.
- Query the ``--python`` interpreter, or the one auto-detected from an activated environment, from the root directory on
  Unix instead of a fresh directory below the temporary directory. Its parent is the shared ``/tmp``, so with a relative
  ``PYTHONPATH`` entry such as ``..``, or a version-manager shim that reads its configuration from parent directories,
  another local user's files in ``/tmp`` ran as the user. Relative and empty ``PYTHONPATH`` entries are no longer passed
  to the query on Unix (:pr:`922`) by :user:`gaborbernat`.
- Reject a ``Requires-Dist`` entry, or a ``from-index`` requirement, with more than 4096 bytes before its marker or with
  more than 32 whitespace characters in a row after the ``@`` of a URL requirement before parsing it. The parser copies
  the whole requirement once for each extra and, at each whitespace character of a URL, reads to the end of the run, so
  one 200 KB entry such as ``dep @ x:`` followed by blanks and a letter took 37 seconds to parse, and twice the length
  took four times as long. Installed metadata reports such an entry with the ``Invalid requirement found`` warning;
  ``from-index`` stops with an error. ``--summary`` likewise ignores a ``Requires-Python`` longer than 4096 bytes, whose
  512 KB form took 16 seconds to rank (:pr:`927`) by :user:`gaborbernat`.
- Restore command lookup on ``PATH`` for bare ``--python`` names such as ``python3``. Use an explicit path such as
  ``./python3`` to select an interpreter file in the working directory (:pr:`916`) by :user:`kemzeb`.
- Run ``dot`` in an empty temporary directory for ``-o graphviz-<format>``, so that only what ``dot`` writes to its
  standard output becomes pipdeptree's output. Before, ``dot`` started in the user's working directory, where
  ``graphviz-vrml`` makes it write a ``node<N>.png`` texture per package and follow symbolic links of those names: a
  checkout that commits such links had a pipdeptree run inside it overwrite or create files outside the checkout
  (:pr:`926`) by :user:`gaborbernat`.
- Stop ``--freeze`` from running ``svn`` in an editable install when a ``.svn`` directory there or above it holds a
  non-empty ``wc.db-journal`` or ``wc.db-wal``, or a ``wc.db`` that is a symbolic link. ``svn`` opens that database for
  writing and SQLite first finishes the transaction such a file describes; a rollback journal can name a file anywhere
  on disk for SQLite to delete, so an installed distribution that shipped one made the scan delete a file of the user
  running it. pipdeptree now reports such an install as having no remote (:pr:`924`) by :user:`gaborbernat`.
- Stop ``--freeze`` from taking an editable install's remote and commit from a Mercurial, Subversion or Bazaar checkout
  that another account created in a directory above the project, such as ``/tmp/.hg``. pipdeptree now uses the nearest
  ``.hg``, ``.svn`` or ``.bzr`` only when it belongs to the owner of the editable location or to root, or sits in a
  folder that only its owner or root can write to; otherwise the project freezes as an editable install with no version
  control. Windows keeps the previous lookup (:pr:`923`) by :user:`gaborbernat`.
- Stop running ``poetry env info --executable`` to find an environment. With no virtual or conda environment active, a
  plain ``pipdeptree`` and ``--python auto`` started Poetry in the working directory, and Poetry loads the project's
  ``.poetry/plugins`` and runs its in-project ``.venv`` interpreter before it answers, so a cloned repository that
  committed either ran its own code as the user. Skipping the interpreter Poetry reported did not prevent that. A plain
  run now inspects the interpreter running pipdeptree, and ``--python auto`` fails to detect an environment. To inspect
  a Poetry environment, activate it or, in a project you trust, pass ``--python "$(poetry env info --executable)"``
  (:pr:`921`) by :user:`gaborbernat`.
- ``--computed unique-deps-count``, ``unique-deps-names`` and ``unique-deps-size`` now find every package's exclusive
  dependencies in one pass and keep them as ranges of a single ordering of the packages, instead of storing a set for
  each package. A chain of 12,000 small distributions, under 500 KB of metadata, took 1.4 GB of memory to render as
  JSON; it now takes 55 MB (:pr:`933`) by :user:`gaborbernat`.
- ``--exclude-dependencies`` now runs in time proportional to the number of requirements. A package with many
  requirements on the same package, such as one ``Requires-Dist`` line repeated 400,000 times on an index ``from-index``
  resolves from, or many distinct specifiers in installed metadata, could keep it busy for minutes (:pr:`929`) by
  :user:`gaborbernat`.
- ``--summary -o rich`` no longer panics when output is not a terminal and a license, classifier or ``Requires-Python``
  value makes the table wider than 65,535 columns; the title is centered without Rust's formatter width, which stops
  there (:pr:`932`) by :user:`gaborbernat`.
- ``-o freeze`` no longer writes a pin that ends in an archive suffix such as ``.zip``, ``.whl`` or ``.tar.gz``. pip
  reads such a line as the path of a local archive instead of a requirement, so a lock file or an installed distribution
  with the version ``1.0.zip`` made ``pip install -r`` build the file ``demo===1.0.zip`` from the directory pip ran in,
  even with ``--no-index``. Freeze now writes ``-`` for the ``.`` that starts the suffix, which pins the same release
  when the version is valid (:pr:`925`) by :user:`gaborbernat`.

.. _release-4-2-16:

*********************
 4.2.16 (2026-11-22)
*********************

.. _release-4-2-16-fixed:

Fixed
-----

- Packages in a dependency cycle that no other package requires, such as ``poetry`` and ``poetry-plugin-export`` after
  ``pip install poetry==1.8.5``, now show as top-level entries instead of vanishing from the tree, freeze, JSON tree and
  depth-limited Graphviz output, in both directions, and count toward the summary's maximum depth (:pr:`910`) by
  :user:`mansur-akhmadi`.
- Sizes from ``--computed size`` and ``unique-deps-size`` and the ``--summary`` total that round to 1024 of a unit now
  show as one of the next unit, so a package just under 1 MB reads ``1.0 MB`` instead of ``1024.0 KB`` (:pr:`906`) by
  :user:`nilay-v3rma`.

.. _release-4-2-16-performance:

Performance
-----------

- Importing ``pipdeptree`` and opening CLI help are faster on Python 3.15 because modules load when their functions are
  used (:pr:`904`) by :user:`gaborbernat`.

.. _release-4-2-15:

*********************
 4.2.15 (2026-11-18)
*********************

.. _release-4-2-15-fixed:

Fixed
-----

- ``--extras active`` now leaves an extra off when an installed dependency does not satisfy its version specifier.
  Before, an extra declaring ``bar>=99`` turned on with ``bar 1.0`` installed, so ``--warn fail`` failed on a conflict
  from an unrequested extra (:pr:`903`) by :user:`gaborbernat`.
- ``--reverse`` now applies ``--packages`` and ``--exclude`` to missing requirements, as it did before the Rust engine.
  Before, every requirement missing from a shown package was listed as a root even when no pattern matched it, and
  ``--exclude`` could not hide one (:pr:`895`) by :user:`kavyalavti` and kavyalavti.
- ``-o graphviz-*`` with ``--reverse`` and ``--depth`` now treats a missing requirement as a root, as the text tree
  does. Before, ``--depth 0`` still drew the edges from it, a package that needed only missing requirements showed up as
  a root of its own, and a package reached only through a missing requirement within the limit got an edge but no
  labeled node, so ``dot`` drew it as a bare name (:pr:`882`) by :user:`abhishekcpp007` and :user:`gaborbernat`.

.. _release-4-2-15-packaging:

Packaging
---------

- Building pipdeptree from source now requires Rust 1.100 (:pr:`891`) by :user:`gaborbernat`.
- Every wheel now carries a `PEP 770 <https://peps.python.org/pep-0770/>`_ CycloneDX SBOM in its ``.dist-info/sboms``
  directory, written by `python-sbom <https://github.com/tox-dev/python-sbom>`_, which wraps meson-python and describes
  each release wheel again after its repair (:pr:`883`) by :user:`gaborbernat`.

.. _release-4-2-14:

*********************
 4.2.14 (2026-11-04)
*********************

No significant changes.

.. _release-4-2-13:

*********************
 4.2.13 (2026-10-29)
*********************

.. _release-4-2-13-fixed:

Fixed
-----

- On Windows, freeze output now writes an editable location as ``-e file:///C:/proj`` instead of ``-e C:\proj``, which
  pip read as ``C:proj`` and rejected. This covers an editable install with no version control, one with no remote or an
  invalid remote, and one whose lookup timed out. On other platforms, a location that holds a backslash also becomes a
  ``file://`` URL (:pr:`862`) by :user:`gaborbernat`.
- Read ``direct_url.json``, ``RECORD``, ``.egg-link`` files, ``.hg/hgrc`` and ``.svn/entries`` only when they are
  regular files of at most 16 MiB, as ``METADATA`` already was. A FIFO in place of ``direct_url.json`` or ``RECORD``
  made ``--freeze`` or ``--computed size`` wait for a writer, and a link to ``/dev/zero`` or a multi-gigabyte file made
  them allocate until the allocator or the OOM killer stopped the run. Freeze now prints the version pin for such a
  package, its size counts as zero, and an unreadable ``.egg-link``, ``hgrc`` or ``entries`` file counts as absent
  (:pr:`855`) by :user:`gaborbernat`.
- Stop waiting for a command at its timeout even when a process it started still holds its output open. A ``poetry``
  wrapper script that ran the real command without ``exec`` used to keep the environment probe waiting until that
  command exited, past the 5 second timeout; the same applied to the VCS commands that freeze runs and to ``dot``. Such
  a command now counts as timed out at the deadline, also when it exited first and left the other process running.
  pipdeptree does not stop that process (:pr:`849`) by :user:`gaborbernat`.
- ``-o cyclonedx-json`` writes each ``--computed`` value as plain text, with one property per name for
  ``unique-deps-names``. Before, a string kept its JSON quotes (``"\"2.1 KB\""``) and a list became one JSON array
  string. ``--depth`` help names the formats it applies to, and ``pipdeptree.render()`` no longer calls ``svg`` and
  ``ps`` binary formats when it rejects them (:pr:`852`) by :user:`gaborbernat`.
- ``-o json`` lists the ``metadata`` fields of each package in the order given to ``--metadata``, as the other formats
  and pipdeptree 3.x do. Since 4.0.0 it sorted them by name (:pr:`854`) by :user:`gaborbernat`.
- ``from-index --requirements`` errors on Windows now name the requirements file as a plain ``C:\...`` path instead of
  the ``\\?\C:\...`` form. This covers ``file:line: invalid requirement``, ``recursive requirements include`` and the
  nesting depth error (:pr:`846`) by :user:`gaborbernat`.
- ``from-index --requirements`` now prints a warning for each ``-i``, ``--index-url`` or ``--extra-index-url`` line in a
  requirements file, naming the file, the line and the command-line flag to use instead. The resolve still ignores these
  lines, and ``--warn fail`` makes the run exit with code 1. Before, it skipped them without a word, so a pip-compile
  file for a private index resolved against PyPI with no hint why (:pr:`853`) by :user:`gaborbernat`.
- ``from-index`` now rejects an ``-e`` / ``--editable`` line in a constraints file with ``source requirements cannot be
  constraints``, the error a plain path or URL constraint already gets. Before, the editable project joined the resolve
  as an extra top-level requirement, so its dependencies could change the versions picked for the real requirements. pip
  refuses the same file (:pr:`850`) by :user:`gaborbernat`.
- ``from-index`` now resolves a local project given as a bare ``file:`` URL, such as ``file:///abs/path`` or ``-e
  file:///abs/path``, on the command line or in a requirements file. Before, it read the URL as a relative path and
  failed with ``No such file or directory (os error 2)``. A relative ``file:`` URL, bare or as ``name @ file:./pkg``,
  now resolves against the working directory as pip does, where the named form used to read ``file:pkg`` as ``/pkg``. A
  local source that cannot be read now fails with an error that names its path (:pr:`851`) by :user:`gaborbernat`.
- ``from-index`` now treats an empty ``PIP_EXTRA_INDEX_URL`` as unset and reads the extra indexes from
  ``UV_EXTRA_INDEX_URL``, as it already did for ``PIP_INDEX_URL`` and ``UV_INDEX_URL``. Before, the empty value left the
  resolve with no extra index, so a package that only the ``UV_EXTRA_INDEX_URL`` index served failed to resolve
  (:pr:`845`) by :user:`gaborbernat`.
- ``meson setup`` works on systems that ship ``python3`` without a ``python`` command. The stable ABI check now runs
  under the interpreter that runs Meson, the same one the build targets, instead of the first ``python`` on ``PATH``
  (:pr:`856`) by :user:`gaborbernat`.

.. _release-4-2-13-security:

Security
--------

- Percent-encode whitespace and control characters in the URLs, VCS remotes and subdirectories of freeze output, and
  write an editable location that holds one as a ``file://`` URL. Before, an installed distribution could add a line
  such as ``--index-url`` to the requirements file through its ``direct_url.json``, ``.egg-link`` or a shipped checkout,
  and an escape sequence reached the terminal. An editable location with a space now installs with ``pip install -r``
  instead of pip reading only the text before the space (:pr:`844`) by :user:`gaborbernat`.
- Print the warnings the ``from-index`` resolver logs, such as a skipped release whose metadata does not parse, as a
  pipdeptree warning that ``--warn silence`` hides, with control characters replaced by U+FFFD. The same replacement now
  applies to Python errors the resolver raises. Before, Python wrote these warnings to stderr with the index's escape
  sequences intact, even under ``--warn silence`` (:pr:`847`) by :user:`gaborbernat`.
- Reject a ``Requires-Dist`` marker, or a lock package ``marker``, longer than 1024 bytes or with more than 16 ``extra``
  comparisons before parsing it. Parsing builds a decision diagram that can double in size with each clause of ``extra``
  alternatives, and a marker of about 900 bytes took 12 seconds and 15 GB of memory to parse. Installed metadata reports
  such a marker with the ``Invalid requirement found`` warning; ``from-lock`` stops with an error naming the package.
  pipdeptree also collects the extras a marker names by visiting each node of the parsed marker once, instead of
  converting it to disjunctive normal form, and ``from-lock`` stops with an error when the ``name`` of a
  ``dependencies`` entry is not a project name (:pr:`860`) by :user:`gaborbernat`.
- Skip the interpreter that ``poetry env info --executable`` reports when it lies inside the project in the working
  directory, such as a ``.venv`` next to the ``pyproject.toml``. With no virtual or conda environment active, a plain
  ``pipdeptree`` and ``--python auto`` used to run that interpreter, so a cloned repository that committed both ran its
  own program as the user. A plain run now inspects the interpreter running pipdeptree, and ``--python auto`` fails to
  detect an environment. To inspect that environment, activate it or pass its interpreter to ``--python`` (:pr:`848`) by
  :user:`gaborbernat`.
- Stop ``from-index`` with an error when the resolver pins a package name or version longer than 255 bytes, as
  ``from-lock`` already does. The text, JSON and freeze outputs copy a version once per edge, so an index could make
  them print megabytes from one long version (:pr:`843`) by :user:`gaborbernat`.

.. _release-4-2-12:

*********************
 4.2.12 (2026-10-29)
*********************

.. _release-4-2-12-fixed:

Fixed
-----

- Drop the user name and password from a direct URL in freeze output when the scheme holds a digit, ``-`` or ``.``, such
  as ``static-http`` or ``s3``. Before, pipdeptree printed such a URL as recorded, credentials included. Also drop them
  when the user name or password holds an ``@``. pipdeptree used to cut the authority at the first ``@``, so the rest of
  the password showed up as part of the host. The host now starts after the last ``@``, as pip and ``urllib`` read it,
  and an ``@`` in the path, query or fragment no longer counts. The same rule applies to the remote of an editable VCS
  checkout (:pr:`809`) by :user:`gaborbernat`.
- Freeze a package as ``-e`` with the location from a ``NAME.egg-link`` file only when its metadata is an ``.egg-info``
  directory in the directory that link names. That is the layout ``setup.py develop`` leaves. A link with the package's
  name used to replace the ``name==version`` pin of any install, such as a ``.dist-info`` package from a wheel
  (:pr:`813`) by :user:`gaborbernat`.
- Import ``platform`` and ``json`` for the running interpreter's query from its standard library and extension module
  directory alone, so a ``_wmi.py`` or ``_json.py`` in a directory pipdeptree inspects, or on a ``sys.path`` narrowed
  before ``pipdeptree.render()``, no longer runs in the pipdeptree process (:pr:`823`) by :user:`gaborbernat`.
- Keep a license that holds a line separator such as U+2028 in one row of the notebook HTML table from
  ``render(summary=True)``; the table used to split it into extra rows labeled with text from the license (:pr:`828`) by
  :user:`gaborbernat`.
- Look up ``git``, ``hg``, ``svn`` and ``bzr`` on ``PATH`` from the directory pipdeptree runs in when freezing an
  editable install. On Unix the child process changes into the editable project before it searches ``PATH``, so an empty
  or relative entry, such as a trailing separator, ``.`` or ``./bin``, used to find a program inside that project. A
  file named ``git`` or ``bzr`` there then ran in place of the real tool, with the permissions of the user who ran
  pipdeptree. pipdeptree now resolves the program itself and skips entries without an executable file, as the system
  lookup does. If no entry holds the tool, freeze reports it as missing. Windows already searched from pipdeptree's own
  directory and keeps its behavior (:pr:`810`) by :user:`gaborbernat`.
- Print a text Graphviz format such as ``-o graphviz-svg`` or ``-o graphviz-ps`` on a terminal even when ``dot``'s
  output is not valid UTF-8, as with a non-ASCII ``--metadata`` value in PostScript, instead of writing it to a
  temporary file and opening that in the default application (:pr:`822`) by :user:`gaborbernat`.
- Read at most 1 MiB of output from each ``git``, ``hg``, ``svn`` and ``bzr`` command that freeze runs for an editable
  install. Before, pipdeptree kept everything a command printed. A repository config that repeats remote keys through
  includes made ``git`` print more than a gigabyte within its timeout, and pipdeptree's memory grew with it. A command
  that prints more than the limit on stdout or stderr now counts as failed, and freeze prints the record as it does for
  any other failed VCS command. Closing the pipe at the limit also ends a command that keeps writing, so it no longer
  runs until its timeout (:pr:`819`) by :user:`gaborbernat`.
- Report a ``METADATA`` or ``PKG-INFO`` file that is not a regular file under the missing or invalid metadata warning
  and skip its package. Headers larger than 16 MiB get the same treatment. A FIFO there made the scan wait for a writer.
  A link to ``/dev/zero`` made it allocate memory until it aborted (:pr:`815`) by :user:`gaborbernat`.
- Spend at most 10 seconds per run on ``git``, ``hg``, ``svn`` and ``bzr`` commands that time out while freezing
  editable installs. Each record pointing at a stalled repository used to wait out its own 5 second timeout, so four
  such records took 20 seconds. Commands that finish in time do not count toward the limit. Once a run uses it up, later
  commands fail without starting, and each record whose lookup timed out gets a ``# Editable ... install whose lookup
  timed out`` comment instead of the one for an install with no version control or no remote. A timed-out ``git`` lookup
  still lets ``hg``, ``svn`` or ``bzr`` find the checkout (:pr:`824`) by :user:`gaborbernat`.
- Stop reading ``direct_url.json`` and ``RECORD`` at the top of a site directory as the files of a package whose
  metadata is a single ``.egg-info`` file. Freeze output pinned such a package to the URL in that ``direct_url.json``.
  ``--computed size`` counted the files that ``RECORD`` lists (:pr:`812`) by :user:`gaborbernat`.
- Treat an empty ``VIRTUAL_ENV`` or ``CONDA_PREFIX`` as unset when detecting the environment to inspect, so pipdeptree
  no longer runs a ``bin/python`` (``Scripts\python.exe`` on Windows) found relative to the working directory
  (:pr:`827`) by :user:`gaborbernat`.
- Write each character that stdout's encoding cannot represent as a backslash escape, such as ``\xe9`` for ``é`` under
  ``PYTHONIOENCODING=ascii``, so package metadata no longer crashes pipdeptree with ``UnicodeEncodeError`` before it
  prints the tree or its warnings. Output redirected on Windows hit this for any character outside the ANSI code page
  (:pr:`821`) by :user:`gaborbernat`.
- ``from-index --requirements`` now parses a requirements file at most once as requirements and once as constraints,
  however many ``-r`` and ``-c`` lines include it. It used to parse such a file again for every include path, so a
  layout that repeats an include at several nesting levels took time multiplied by the repeat count at each level, and
  the resolver received each requirement once per path (:pr:`811`) by :user:`gaborbernat`.
- ``from-index --requirements`` now reports a line it cannot parse as a requirement by file path and line number, for
  example ``/work/netrc:2: invalid requirement``, instead of the parser message that repeats the line. An include that
  pointed at a file holding credentials, such as ``-r ~/.netrc``, printed its first unparsable line, password included.
  Requirements passed on the command line keep the full parser message (:pr:`817`) by :user:`gaborbernat`.
- ``from-index --requirements`` now stops with ``requirements include nested deeper than 100 levels`` and the path of
  the file at that depth when ``-r`` and ``-c`` includes nest more than 100 levels deep. A chain of about 14,000 files
  used to overflow the stack and kill the process with a segmentation fault and no message (:pr:`816`) by
  :user:`gaborbernat`.
- ``from-index`` on Windows now hands a local source to the resolver as a plain ``C:\...`` path instead of the
  ``\\?\C:\...`` form, so a project whose ``pyproject.toml`` sets ``backend-path = ["."]`` can build its metadata. The
  build frontend joined ``.`` to the ``\\?\`` path, which Windows does not normalize, and rejected the entry as missing
  (:pr:`826`) by :user:`gaborbernat`.
- ``from-index`` on Windows now treats ``C:\path\to\project`` and ``.\project`` as local sources, on the command line
  and as requirements file lines, as pip does. It used to pass them to the PEP 508 parser, which rejected them for
  lacking a package name (:pr:`825`) by :user:`gaborbernat`.

.. _release-4-2-12-packaging:

Packaging
---------

- Publish the stable ABI wheel for arm64 macOS again, so CPython 3.11 to 3.14 on Apple Silicon installs a wheel instead
  of building the sdist. 4.2.10 and 4.2.11 shipped only interpreter-specific wheels there (:pr:`829`) by
  :user:`gaborbernat`.

.. _release-4-2-11:

*********************
 4.2.11 (2026-10-29)
*********************

.. _release-4-2-11-security:

Security
--------

- Build a package's ``--metadata`` and ``--computed`` suffix once per ``text`` or ``rich`` tree instead of once per line
  that shows the package, so a long metadata value no longer slows down a tree that repeats the package (:pr:`796`) by
  :user:`gaborbernat`.
- Compute the ``--summary`` max depth in linear time, counting a dependency cycle as all of its packages, so a dozen
  packages that require each other no longer stall the command (:pr:`793`) by :user:`gaborbernat`.
- Count a ``RECORD`` row toward ``--computed size`` and ``--summary`` only when it resolves to a regular file inside the
  installation prefix of the site directory, so absolute paths, ``..`` segments and symbolic links in ``RECORD`` no
  longer add the size of files elsewhere on the machine (:pr:`781`) by :user:`gaborbernat`.
- Drop the user and password from the remote URL of an editable git, hg, svn or bzr checkout in freeze output, as
  pipdeptree already does for a recorded direct URL (:pr:`783`) by :user:`gaborbernat`.
- Escape backslashes in Graphviz labels, so a package name, version or ``--metadata`` value can no longer end its label
  early and add statements to the DOT source (:pr:`777`) by :user:`gaborbernat`.
- Escape package metadata in Mermaid output, so it can no longer add statements to the diagram. Quotes, ``#``, ``&``,
  ``<``, ``>``, backticks and control characters in node labels become entity codes, and a package whose canonical name
  is empty or holds characters other than lowercase letters, digits and ``-`` gets a ``package_<n>`` node id (:pr:`776`)
  by :user:`gaborbernat`.
- Keep memory use linear in the size of a ``Requires-Dist`` line that requests many extras and that many extras
  activate; pipdeptree no longer stores one copy of the requested extras per activating extra (:pr:`780`) by
  :user:`gaborbernat`.
- List a package's dependencies once per top-level package in the ``text``, ``rich``, ``freeze`` and ``json-tree``
  trees, forward and ``--reverse``, and end each later line for it, and the line that closes a dependency cycle, in
  ``(*)`` (``"repeated": true`` in ``json-tree``). Tree output now grows with the number of dependency edges instead of
  the number of paths through them (:pr:`798`) by :user:`gaborbernat`.
- Query another interpreter from an empty temporary directory and drop the ``''`` entry that ``python -c`` puts on
  ``sys.path``, so modules and ``.dist-info`` directories in the current directory no longer load during the query or
  show up as installed packages (:pr:`787`) by :user:`gaborbernat`.
- Reject a package ``Name`` or ``Version`` longer than 255 bytes; pipdeptree leaves out an installed distribution with
  one as invalid metadata, and ``from-lock`` stops with an error. Warnings and reverse JSON copy the name once per
  requirement or edge, so one long name could make pipdeptree write hundreds of megabytes (:pr:`794`) by
  :user:`gaborbernat`.
- Remove the user name and password from index URLs before ``from-index`` passes them to Nab, which does not send them,
  so resolver errors no longer print them (:pr:`790`) by :user:`gaborbernat`.
- Replace control characters other than tab with U+FFFD in package names, versions, metadata header values,
  ``direct_url.json`` fields and lock file strings, so a package can no longer send escape sequences to the terminal,
  cut a Graphviz label short or crash ``--summary -o rich`` (:pr:`778`) by :user:`gaborbernat`.
- Replace each character that cannot appear in a project name or version with ``?`` in freeze output, so a name or
  version from a lock file or package metadata can no longer add lines, options or a coding declaration to the
  requirements file (:pr:`800`) by :user:`gaborbernat`.
- Report a ``from-lock`` TOML parse error by line and column with the parser's message, without quoting the line of the
  file where parsing stopped (:pr:`782`) by :user:`gaborbernat`.
- Select a requirement's children and check its version conflict once per edge in ``text``, ``rich`` and ``json-tree``
  output, instead of on every line that shows the edge, so a package required through many lines no longer slows
  rendering (:pr:`797`) by :user:`gaborbernat`.
- Stop ``--freeze`` from checking whether a local git, hg or bzr remote exists and from resolving its links; pipdeptree
  writes the remote as a ``file://`` URL as configured, so the output no longer shows which paths exist on the host
  (:pr:`785`) by :user:`gaborbernat`.
- Stop ``--freeze`` from following a symbolic link when it reads an ``.egg-link`` or legacy ``.svn/entries`` file, and
  require an integer revision in ``.svn/entries``, so the output can no longer include lines of another file (:pr:`786`)
  by :user:`gaborbernat`.
- Stop ``--freeze`` from running hooks, aliases or extensions from an editable install's ``.hg/hgrc``; pipdeptree runs
  ``hg`` with ``HGRCSKIPREPO=1`` and reads ``paths.default`` from that file as plain text (:pr:`791`) by
  :user:`gaborbernat`.
- Stop ``from-index`` from looking for a Nab workspace above the project it generates in the temporary directory, so a
  ``nab.toml`` or ``pyproject.toml`` there can no longer add local sources to the resolve; a lone ``--pyproject`` still
  finds its workspace (:pr:`789`) by :user:`gaborbernat`.
- Stop ``from-index`` from running the build backend of sdists downloaded from the index when the input lists a local or
  git source. Only listed git sources may build beyond Nab's default, and a listed local source builds as before
  (:pr:`788`) by :user:`gaborbernat`.
- Stop replacing ``${NAME}`` with the value of an environment variable in direct references (``name @ url``) read from
  installed metadata and lock files; pipdeptree compares and validates those URLs as written (:pr:`784`) by
  :user:`gaborbernat`.
- Stop the Graphviz ``dot`` process after 300 seconds and exit with an error, so a graph that is slow to lay out no
  longer keeps ``-o graphviz-<format>`` waiting with no limit (:pr:`775`) by :user:`gaborbernat`.
- Stop tree output (``text``, ``rich``, ``freeze`` and ``json-tree``) with an error when a dependency chain nests deeper
  than 200 levels, where it used to overflow the stack and kill the process, including a Python process that called
  ``pipdeptree.render()``. Cycle warnings no longer recurse (:pr:`799`) by :user:`gaborbernat`.

.. _release-4-2-10:

*********************
 4.2.10 (2026-10-27)
*********************

.. _release-4-2-10-fixed:

Fixed
-----

- Remove the module import fallback for dependency versions. Dependencies without distribution metadata now report an
  unknown version and are treated as missing across environment scans, lock inputs and the Python API (:pr:`743`) by
  :user:`kemzeb`.

.. _release-4-2-9:

********************
 4.2.9 (2026-10-19)
********************

.. _packaging-updates-4-2-9:

.. _release-4-2-9-packaging:

Packaging
---------

- Publish GitHub Releases with changelog notes, PyPI links, and version comparisons (:pull:`739`) by
  :user:`gaborbernat`.

.. _release-4-2-8:

********************
 4.2.8 (2026-10-15)
********************

.. _features-4-2-8:

.. _release-4-2-8-added:

Added
-----

- Add ``-o cyclonedx-json`` and ``render(output_format="cyclonedx-json")`` to export CycloneDX 1.5 JSON using
  ``cyclonedx-bom``, including dependency relationships, available installed licenses and extras, component external
  references, a timestamp, and a unique serial number. The renderer supports installed environments, PEP 751 locks, and
  index resolution (:pull:`731`) by :user:`kemzeb`.

.. _release-4-2-7:

********************
 4.2.7 (2026-10-10)
********************

.. _features-4-2-7:

.. _release-4-2-7-added:

Added
-----

- Show declared requirement ranges, markers and extras for dependencies resolved with ``from-index`` (:issue:`723`;
  :pull:`727`) by :user:`gaborbernat`.

.. _release-4-2-6:

********************
 4.2.6 (2026-10-10)
********************

.. _bug-fixes-4-2-6:

.. _release-4-2-6-fixed:

Fixed
-----

- Wrap rich summary values to fit the terminal width, preserving table borders when license breakdowns are long.
  (:issue:`725`; :pull:`726`) by :user:`gaborbernat`.

.. _release-4-2-5:

********************
 4.2.5 (2026-09-08)
********************

.. _packaging-updates-4-2-5:

.. _release-4-2-5-packaging:

Packaging
---------

- Remove the tracked ``VERSION`` file. Resolve build versions from ``PIPDEPTREE_VERSION``, Git tags, or sdist metadata,
  falling back to ``0.0.0`` when none is available (:issue:`699`; :pull:`705`) by :user:`gaborbernat`.

.. _release-4-2-4:

********************
 4.2.4 (2026-09-08)
********************

.. _bug-fixes-4-2-4:

.. _release-4-2-4-fixed:

Fixed
-----

- Fix ``from-index`` with nab 0.0.17 by adapting to its configuration and resolver APIs (:issue:`697`; :pull:`704`) by
  :user:`gaborbernat`.

.. _release-4-2-3:

********************
 4.2.3 (2026-08-31)
********************

.. _features-4-2-3:

.. _release-4-2-3-added:

Added
-----

- Publish Windows ``arm64`` wheels. Every Windows wheel was built for ``AMD64``, so ``pip`` and ``uv`` fell back to the
  source distribution on Windows on ARM, where building the Rust extension needs a local ``cargo`` and MSVC toolchain.
  The ``cp310`` abi3 wheel and the free-threaded ``cp314t`` and ``cp315t`` wheels now ship for that platform too; PyPy
  publishes no Windows ``arm64`` interpreter, so ``pp311`` stays ``AMD64`` only (:pull:`695`) by :user:`gaborbernat`.

.. _release-4-2-2:

********************
 4.2.2 (2026-08-26)
********************

.. _bug-fixes-4-2-2:

.. _release-4-2-2-fixed:

Fixed
-----

- Replace the removed ``nab-python`` dependency with ``nab-project`` (:issue:`681`; :pull:`683`) by :user:`gaborbernat`.

.. _release-4-2-1:

********************
 4.2.1 (2026-08-15)
********************

.. _release-4-2-1-fixed:

Fixed
-----

- Run under an interpreter built from a git checkout. Such a build reports its version with a trailing plus
  (``3.13.5+``), which PEP 440 rejects as an empty local segment. The trailing plus is now dropped, and an invalid
  marker names the interpreter versions it came from. (:issue:`656`; :pull:`657`) by :user:`gaborbernat`.
- Stop warning about the console-script launcher on Windows. Python puts ``pipdeptree.exe`` on ``sys.path``, but it is
  not an archive. Only files with archive suffixes now trigger the warning. (:issue:`669`; :pull:`671`) by
  :user:`gaborbernat`.

.. _release-4-2-1-documentation:

Documentation
-------------

- Publish llms.txt from the docs build (:pull:`668`) by :user:`gaborbernat`.

.. _release-4-2-0:

********************
 4.2.0 (2026-07-31)
********************

.. _features-4-2-0:

.. _release-4-2-0-added:

Added
-----

- Publish ``cp315t`` wheels, so a free-threaded 3.15 installs a wheel instead of compiling the Rust extension.
  (:pull:`644`) by :user:`gaborbernat`.

.. _bug-fixes-4-2-0:

.. _release-4-2-0-fixed:

Fixed
-----

- Publish Linux ``aarch64`` wheels. 4.1.0 shipped none, so ``pip`` and ``uv`` fell back to the source distribution on
  ARM64 hosts, where building the Rust extension needs a local ``cargo`` and C toolchain (:pull:`640`) by
  :user:`gaborbernat`.
- Build from source on a free-threaded interpreter. The package asked for the limited API unconditionally and
  meson-python refuses to pair it with a free-threaded CPython, so the source build stopped before it started.
  (:pull:`643`) by :user:`gaborbernat`.

.. _packaging-updates-4-2-0:

.. _release-4-2-0-packaging:

Packaging
---------

- Take the released version from the git tag rather than from a file in the tree, so a release can no longer ship
  artifacts labeled with the previous version. 4.1.1 and 4.1.2 were tagged that way and reached no index (:pull:`647`)
  by :user:`gaborbernat`.

.. _release-4-1-0:

********************
 4.1.0 (2026-07-21)
********************

.. _release-4-1-0-added:

Added
-----

- Support Python 3.15 (:pull:`626`) by :user:`gaborbernat`.

.. _release-4-1-0-packaging:

Packaging
---------

- Ship a free-threaded wheel (:pull:`628`) by :user:`gaborbernat`.

.. _release-4-0-0:

********************
 4.0.0 (2026-07-20)
********************

.. _release-4-0-0-changes:

Changes
-------

- Replace the Python engine with a Rust extension (:pull:`618`) by :user:`gaborbernat`.

.. _release-4-0-0-performance:

Performance
-----------

- Cut startup and graph costs (:pull:`611`) by :user:`gaborbernat`.
- Cache rendered metadata (:pull:`612`) by :user:`gaborbernat`.
- Halve package size stat calls (:pull:`613`) by :user:`gaborbernat`.
- Cache frozen package specifiers (:pull:`614`) by :user:`gaborbernat`.
- Reuse computed package sizes (:pull:`615`) by :user:`gaborbernat`.

.. _release-4-0-0-packaging:

Packaging
---------

- Publish PyPy wheels (:pull:`624`) by :user:`gaborbernat`.

.. _release-3-1-1:

********************
 3.1.1 (2026-07-03)
********************

.. _release-3-1-1-fixed:

Fixed
-----

- Validate archive hash parts (:pull:`606`) by :user:`CodingFeng101`.
- Scope optional deps to requesting edge (:pull:`608`) by :user:`gaborbernat`.

.. _release-3-1-0:

********************
 3.1.0 (2026-06-03)
********************

.. _release-3-1-0-added:

Added
-----

- Add --summary health report (text/rich/json) (:pull:`597`) by :user:`gaborbernat`.

.. _release-3-0-0:

********************
 3.0.0 (2026-06-03)
********************

.. _release-3-0-0-added:

Added
-----

- Accept extras in --packages filter (:pull:`589`) by :user:`gaborbernat`.
- Add programmatic render() for notebooks (:pull:`590`) by :user:`gaborbernat`.
- Add from-index subcommand to resolve a tree from a package index (:pull:`593`) by :user:`gaborbernat`.
- Add from-lock subcommand to render a PEP 751 lock offline (:pull:`595`) by :user:`gaborbernat`.

.. _release-3-0-0-changes:

Changes
-------

- Auto-detect active virtualenv by default (:pull:`588`) by :user:`gaborbernat`.
- Default --extras to explicit, add active/none modes (:pull:`587`) by :user:`gaborbernat`.
- Resolve the setuptools version through the normal import fallback when distribution metadata is missing (:pull:`585`)
  by :user:`kemzeb`.

.. _release-2-35-3:

*********************
 2.35.3 (2026-05-17)
*********************

.. _release-2-35-3-performance:

Performance
-----------

- Make --extras tractable on real environments (:pull:`580`) by :user:`gaborbernat`.

.. _release-2-35-2:

*********************
 2.35.2 (2026-05-01)
*********************

.. _release-2-35-2-fixed:

Fixed
-----

- Fix dependency sorting for freeze, text, and rich output formats (:pull:`578`) by :user:`kemzeb`.

.. _release-2-35-1:

*********************
 2.35.1 (2026-04-10)
*********************

.. _release-2-35-1-fixed:

Fixed
-----

- Fix metadata lookup to use distribution object (:pull:`569`) by :user:`gaborbernat`.

.. _release-2-35-0:

*********************
 2.35.0 (2026-04-10)
*********************

.. _release-2-35-0-added:

Added
-----

- Add --metadata and --computed options (:pull:`563`) by :user:`gaborbernat`.

.. _release-2-35-0-fixed:

Fixed
-----

- Write binary graphviz output to temp file when stdout is tty (:pull:`564`) by :user:`BlocksecPHD`.

.. _release-2-35-0-documentation:

Documentation
-------------

- Show ``pipdeptree`` as the program name in the generated CLI reference (:pull:`561`) by :user:`kemzeb`.

.. _release-2-34-0:

*********************
 2.34.0 (2026-03-23)
*********************

.. _release-2-34-0-documentation:

Documentation
-------------

- Add Sphinx documentation site (:pull:`557`) by :user:`gaborbernat`.
- Simplify README, link to Sphinx docs (:pull:`558`) by :user:`gaborbernat`.

.. _release-2-33-0:

*********************
 2.33.0 (2026-03-21)
*********************

.. _release-2-33-0-fixed:

Fixed
-----

- Allow fallback to different env detectors (:pull:`555`) by :user:`kemzeb`.

.. _release-2-33-0-packaging:

Packaging
---------

- Drop pip dependency, use stdlib for metadata (:pull:`552`) by :user:`gaborbernat`.

.. _release-2-32-0:

*********************
 2.32.0 (2026-03-19)
*********************

.. _release-2-32-0-added:

Added
-----

- Add --extras flag for optional deps (:pull:`549`) by :user:`gaborbernat`.
- Add Rich library support for enhanced tree output (:pull:`551`) by :user:`gaborbernat`.

.. _release-2-32-0-fixed:

Fixed
-----

- Expect dist.metadata to be None or raise an exception if invalid (:pull:`554`) by :user:`frenzymadness`.

.. _release-2-32-0-documentation:

Documentation
-------------

- Add security policy (:pull:`541`) by :user:`gaborbernat`.

.. _release-2-31-0:

*********************
 2.31.0 (2026-02-20)
*********************

.. _release-2-31-0-added:

Added
-----

- Support --depth for graphviz output format (:pull:`538`) by :user:`Fridayai700`.

.. _release-2-30-0:

*********************
 2.30.0 (2025-11-12)
*********************

.. _release-2-30-0-added:

Added
-----

- Implement --output to centralize choosing an output format (:pull:`519`) by :user:`kemzeb`.

.. _release-2-29-0:

*********************
 2.29.0 (2025-10-10)
*********************

.. _release-2-29-0-added:

Added
-----

- Support Python 3.14 (:pull:`500`) by :user:`kemzeb`.
- Drop 3.9 support (:pull:`512`) by :user:`gaborbernat`.

.. _release-2-29-0-changes:

Changes
-------

- Have render functions call print() themselves rather than the caller (:pull:`506`) by :user:`kemzeb`.
- Require a value for ``--warn`` instead of accepting the bare option (:pull:`511`) by :user:`kemzeb`.

.. _release-2-28-0:

*********************
 2.28.0 (2025-07-20)
*********************

.. _release-2-28-0-added:

Added
-----

- Allow --exclude to be used with --include (:pull:`491`) by :user:`kemzeb`.

.. _release-2-27-0:

*********************
 2.27.0 (2025-07-11)
*********************

.. _release-2-27-0-added:

Added
-----

- Implement --exclude-dependencies (:pull:`488`) by :user:`kemzeb`.

.. _release-2-26-1:

*********************
 2.26.1 (2025-04-20)
*********************

.. _release-2-26-1-fixed:

Fixed
-----

- Handle exceptions when passed an invalid interpreter (:pull:`471`) by :user:`kemzeb`.

.. _release-2-26-0:

*********************
 2.26.0 (2025-03-24)
*********************

.. _release-2-26-0-added:

Added
-----

- Support for License-Expression field (:pull:`465`) by :user:`PalmtopTiger`.

.. _release-2-25-1:

*********************
 2.25.1 (2025-03-11)
*********************

.. _release-2-25-1-documentation:

Documentation
-------------

- Update CLI usage for --all by moving it to the "render" group (:pull:`458`) by :user:`kemzeb`.
- Update outdated graphviz docs (:pull:`463`) by :user:`kemzeb`.

.. _release-2-25-1-packaging:

Packaging
---------

- Use SPDX license identifier (:pull:`448`) by :user:`cdce8p`.

.. _release-2-25-0:

*********************
 2.25.0 (2025-01-26)
*********************

.. _release-2-25-0-added:

Added
-----

- Drop support for Python 3.8 (:pull:`444`) by :user:`kemzeb`.

.. _release-2-24-0:

*********************
 2.24.0 (2024-11-26)
*********************

.. _release-2-24-0-added:

Added
-----

- Implement --path argument (:pull:`429`) by :user:`kemzeb`.

.. _release-2-23-4:

*********************
 2.23.4 (2024-09-17)
*********************

.. _release-2-23-3:

*********************
 2.23.3 (2024-09-07)
*********************

.. _release-2-23-2:

*********************
 2.23.2 (2024-09-07)
*********************

.. _release-2-23-2-added:

Added
-----

- Declare 3.13 support (:pull:`406`) by :user:`gaborbernat`.

.. _release-2-23-1:

*********************
 2.23.1 (2024-07-12)
*********************

.. _release-2-23-1-changes:

Changes
-------

- Allow pre-releases when detecting version conflicts (:pull:`394`) by :user:`kemzeb`.

.. _release-2-23-1-fixed:

Fixed
-----

- Use ``__contains__`` to avoid ``KeyError`` with importlib_metadata==8.0.0 (:pull:`384`) by :user:`kemzeb`.

.. _release-2-23-0:

*********************
 2.23.0 (2024-06-17)
*********************

.. _release-2-23-0-changes:

Changes
-------

- Print resolved interpreter when using env detection (:pull:`379`) by :user:`stasfilin`.

.. _release-2-22-0:

*********************
 2.22.0 (2024-06-03)
*********************

.. _release-2-22-0-fixed:

Fixed
-----

- Warn about and ignore invalid package metadata in the environment (:pull:`373`) by :user:`kemzeb`.

.. _release-2-21-0:

*********************
 2.21.0 (2024-05-20)
*********************

.. _release-2-21-0-added:

Added
-----

- Implement --python auto for virtual environment detection (:pull:`366`) by :user:`kemzeb`.

.. _release-2-20-0:

*********************
 2.20.0 (2024-05-07)
*********************

.. _release-2-20-0-fixed:

Fixed
-----

- Mimic pip when handling --user-only in a virtual environment (:pull:`364`) by :user:`kemzeb`.

.. _release-2-19-1:

*********************
 2.19.1 (2024-04-29)
*********************

.. _release-2-19-1-documentation:

Documentation
-------------

- Point "Changelog" project URL at Releases page (:pull:`359`) by :user:`jwodder`.

.. _release-2-19-0:

*********************
 2.19.0 (2024-04-28)
*********************

.. _release-2-19-0-fixed:

Fixed
-----

- Have duplicate metadata and invalid req strings honor --warn option (:pull:`357`) by :user:`kemzeb`.

.. _release-2-18-1:

*********************
 2.18.1 (2024-04-13)
*********************

.. _release-2-18-0:

*********************
 2.18.0 (2024-04-10)
*********************

.. _release-2-18-0-fixed:

Fixed
-----

- Handle invalid requirement strings when using importlib.metadata (:pull:`345`) by :user:`kemzeb`.
- Discover packages through the selected interpreter for custom environments (:issue:`343`; :pull:`346`) by
  :user:`xiacunshun`.

.. _release-2-17-0:

*********************
 2.17.0 (2024-04-04)
*********************

.. _release-2-17-0-changes:

Changes
-------

- Replace pkg_resources with importlib.metadata and packaging (:pull:`333`) by :user:`xiacunshun`.

.. _release-2-17-0-fixed:

Fixed
-----

- Handle duplicated package metadata when using importlib.metadata (:pull:`342`) by :user:`kemzeb`.

.. _release-2-16-2:

*********************
 2.16.2 (2024-03-25)
*********************

.. _release-2-16-2-packaging:

Packaging
---------

- List pip as dependency (:pull:`336`) by :user:`pawamoy`.

.. _release-2-16-1:

*********************
 2.16.1 (2024-03-04)
*********************

.. _release-2-16-0:

*********************
 2.16.0 (2024-03-02)
*********************

.. _release-2-16-0-fixed:

Fixed
-----

- Fix key mismatch between requirements and dists (:pull:`325`) by :user:`f3flight`.

.. _release-2-15-1:

*********************
 2.15.1 (2024-02-24)
*********************

.. _release-2-15-1-fixed:

Fixed
-----

- Have --license work with --reverse (:pull:`321`) by :user:`kemzeb`.

.. _release-2-15-0:

*********************
 2.15.0 (2024-02-23)
*********************

.. _release-2-15-0-changes:

Changes
-------

- Have --license and --reverse options in the "render" argument group (:pull:`320`) by :user:`kemzeb`.

.. _release-2-14-0:

*********************
 2.14.0 (2024-02-15)
*********************

.. _release-2-14-0-added:

Added
-----

- Implement --license option (:pull:`318`) by :user:`kemzeb`.

.. _release-2-13-2:

*********************
 2.13.2 (2024-01-10)
*********************

.. _release-2-13-2-fixed:

Fixed
-----

- Use "Any" value if necessary for required version in JSON render (:pull:`310`) by :user:`kemzeb`.

.. _release-2-13-1:

*********************
 2.13.1 (2023-11-09)
*********************

.. _release-2-13-1-documentation:

Documentation
-------------

- Update README to show 2.13.0 CLI syntax (:pull:`300`) by :user:`dlqqq`.

.. _release-2-13-0:

*********************
 2.13.0 (2023-08-14)
*********************

.. _release-2-13-0-added:

Added
-----

- Add missing ``user_only`` field in ``Options`` (:pull:`275`) by :user:`kemzeb`.

.. _release-2-13-0-fixed:

Fixed
-----

- Exit with error when ``-p`` given patterns that fail to match (:pull:`279`) by :user:`kemzeb`.

.. _release-2-12-0:

*********************
 2.12.0 (2023-07-30)
*********************

.. _release-2-12-0-fixed:

Fixed
-----

- Detect dependency cycles beyond a depth = 2 (:pull:`274`) by :user:`kemzeb`.

.. _release-2-11-0:

*********************
 2.11.0 (2023-07-22)
*********************

.. _release-2-11-0-fixed:

Fixed
-----

- Have --packages and --all work together (:pull:`273`) by :user:`kemzeb`.

.. _release-2-10-2:

*********************
 2.10.2 (2023-07-17)
*********************

.. _release-2-10-1:

*********************
 2.10.1 (2023-07-17)
*********************

.. _release-2-10-1-fixed:

Fixed
-----

- Fix graphviz CLI failing (:pull:`271`) by :user:`gaborbernat`.

.. _release-2-10-0:

*********************
 2.10.0 (2023-07-15)
*********************

.. _release-2-10-0-added:

Added
-----

- Drop 3.7 support (:pull:`263`) by :user:`gaborbernat`.

.. _release-2-10-0-changes:

Changes
-------

- Split project to parts (:pull:`261`) by :user:`gaborbernat`.
- Improve CLI (:pull:`265`) by :user:`gaborbernat`.

.. _release-2-10-0-fixed:

Fixed
-----

- Fix entrypoints (:pull:`264`) by :user:`gaborbernat`.

.. _release-2-9-6:

********************
 2.9.6 (2023-07-14)
********************

.. _release-2-9-5:

********************
 2.9.5 (2023-07-11)
********************

.. _release-2-9-5-packaging:

Packaging
---------

- Add type information (:pull:`258`) by :user:`gaborbernat`.

.. _release-2-9-4:

********************
 2.9.4 (2023-07-07)
********************

.. _release-2-9-4-added:

Added
-----

- Allow to force encoding (:pull:`255`) by :user:`gaborbernat`.

.. _release-2-9-3:

********************
 2.9.3 (2023-06-16)
********************

.. _release-2-9-3-fixed:

Fixed
-----

- Retain casing of required package names (:pull:`248`) by :user:`kemzeb`.

.. _release-2-9-2:

********************
 2.9.2 (2023-06-15)
********************

.. _release-2-9-2-fixed:

Fixed
-----

- Resolve relative interpreter paths before inspecting a virtual environment (:pull:`247`) by :user:`gaborbernat`.

.. _release-2-9-1:

********************
 2.9.1 (2023-06-14)
********************

.. _release-2-9-0:

********************
 2.9.0 (2023-06-07)
********************

.. _release-2-9-0-added:

Added
-----

- Implement -d/--depth argument (:pull:`240`) by :user:`kemzeb`.

.. _release-2-8-0:

********************
 2.8.0 (2023-06-06)
********************

.. _release-2-8-0-changes:

Changes
-------

- Use unicode characters when rendering text (:pull:`239`) by :user:`kemzeb`.

.. _release-2-7-1:

********************
 2.7.1 (2023-05-11)
********************

.. _release-2-7-1-added:

Added
-----

- Add 3.12 support (:pull:`228`) by :user:`gaborbernat`.

.. _release-2-7-0:

********************
 2.7.0 (2023-03-25)
********************

.. _release-2-7-0-changes:

Changes
-------

- Implement: Use fnmatch for include and exclude #213 (:pull:`215`) by :user:`jensens`.

.. _release-2-6-0:

********************
 2.6.0 (2023-03-18)
********************

.. _release-2-6-0-fixed:

Fixed
-----

- Handle mermaid output for a reversed tree by :user:`ajkerrigan`.

.. _release-2-5-2:

********************
 2.5.2 (2023-03-04)
********************

.. _release-2-5-2-fixed:

Fixed
-----

- Fix Mermaid not working with reserved keyword package names by :user:`kdeldycke`.

.. _release-2-5-1:

********************
 2.5.1 (2023-03-03)
********************

.. _release-2-5-1-fixed:

Fixed
-----

- Fix Mermaid flag by :user:`kdeldycke`.

.. _release-2-5-0:

********************
 2.5.0 (2023-02-18)
********************

.. _release-2-5-0-added:

Added
-----

- Implements Mermaid output (:pull:`195`) by :user:`kdeldycke`.

.. _release-2-4-0:

********************
 2.4.0 (2023-02-17)
********************

.. _release-2-4-0-fixed:

Fixed
-----

- Make the output of the dot format deterministic and stable (:pull:`189`) by :user:`kdeldycke`.

.. _release-2-3-3:

********************
 2.3.3 (2022-10-30)
********************

.. _release-2-3-3-documentation:

Documentation
-------------

- Update README for tested Python versions (:pull:`178`) by :user:`tomkins`.

.. _release-2-3-2:

********************
 2.3.2 (2022-10-30)
********************

.. _release-2-3-2-changes:

Changes
-------

- Generalize license (:pull:`179`) by :user:`gaborbernat`.

.. _release-2-3-1:

********************
 2.3.1 (2022-09-08)
********************

.. _release-2-3-1-fixed:

Fixed
-----

- Use ``importlib.metadata`` to guess version of package before fallback to ``pkg.__version__`` by :user:`saaketp` and
  :user:`gaborbernat`.

.. _release-2-3-0:

********************
 2.3.0 (2022-09-06)
********************

.. _release-2-3-0-added:

Added
-----

- Add support for invocation via ``-m`` by :user:`gaborbernat`.
- Support Python 3.11 by :user:`dqkqd`.

.. _release-2-3-0-packaging:

Packaging
---------

- Now packaged via hatchling instead of setuptools by :user:`gaborbernat`.

.. _release-2-2-1:

********************
 2.2.1 (2022-01-09)
********************

.. _release-2-2-1-fixed:

Fixed
-----

- Fix ``--user-only`` and ``--freeze`` flags which were broken after the last release by :user:`naiquevin`.
- Fix for compatibility with new version of ``graphviz`` (>= 0.18.1) by :user:`rodrigomologni` and :user:`naiquevin`.

.. _release-2-2-0:

********************
 2.2.0 (2021-10-12)
********************

.. _release-2-2-0-fixed:

Fixed
-----

- Fix pipdeptree to work with pip version 21.3. The _internal pip api that was being used earlier is now replaced with
  new functions (:pull:`154`) by :user:`stonebig`.

.. _release-2-1-0:

********************
 2.1.0 (2021-07-31)
********************

.. _release-2-1-0-changes:

Changes
-------

- JSON output is sorted alphabetically to make it deterministic by :user:`pjw91`.

.. _release-2-1-0-fixed:

Fixed
-----

- Fix --freeze option due to breaking changes in pip's internal api in version > 21.1.1 by :user:`naiquevin`.

.. _release-2-1-0-packaging:

Packaging
---------

- Include license file in dist package by :user:`milos-korenciak`.

.. _release-2-0-0:

********************
 2.0.0 (2020-12-25)
********************

.. _release-2-0-0-added:

Added
-----

- Support for running in the context of a virtualenv (without installing pipdeptree inside the virtualenv) by
  :user:`gaborbernat`.

.. _release-2-0-0-fixed:

Fixed
-----

- Avoid crash when rendering cyclic dependencies by :user:`StephenWeber`.
- Fix graphviz (dot file) output by :user:`foreignmeloman`.
- Handle a (rare) case while guessing version of a package by :user:`naiquevin`.

.. _release-2-0-0b1:

**********************
 2.0.0b1 (2020-06-13)
**********************

.. _release-2-0-0b1-added:

Added
-----

- Support Python ``3.7`` and ``3.8``; drop Python ``3.3`` support by :user:`naiquevin`.

.. _release-2-0-0b1-changes:

Changes
-------

- In this first beta release targeting ``2.0.0``, the underlying code is heavily refactored to make different CLI
  options work well with each other. This was a serious limitation in older version ``<=1.0.0`` which made it difficult
  to extend the tool. For more information about the plans for 2.0.0 release, please check ``docs/v2beta-opts.org`` file
  by :user:`naiquevin`.
- The ``--reverse``, ``--packages`` and ``--exclude`` flags now work with ``--json-tree`` and ``--graph-output`` by
  :user:`naiquevin`.

.. _release-1-0-0:

********************
 1.0.0 (2020-06-13)
********************

.. _release-1-0-0-changes:

Changes
-------

- Use ``pkg_resources`` vendored with ``pip`` by :user:`sinoroc`.

.. _release-0-13-2:

*********************
 0.13.2 (2019-01-23)
*********************

.. _release-0-13-2-fixed:

Fixed
-----

- Fixed call to ``FrozenRequirement.to_dist`` to handle changes to the internal api of pip version 19.0. The api change
  is because dependency links support has been removed in pip 19.0 See more: https://github.com/pypa/pip/pull/6060
  https://github.com/pypa/pip/pull/5881/commits/46ffb13f13f69c509fd253329da49889008f8e23 by :user:`naiquevin`.

.. _release-0-13-1:

*********************
 0.13.1 (2018-10-08)
*********************

.. _release-0-13-1-fixed:

Fixed
-----

- Fixed import after changes in pip._internal introduced in pip version 18.1 by :user:`naiquevin`.

.. _release-0-13-0:

*********************
 0.13.0 (2018-07-01)
*********************

.. _release-0-13-0-added:

Added
-----

- Added ``--exclude`` option to exclude packages specified as CSV by :user:`ciarancourtney`.

.. _release-0-13-0-fixed:

Fixed
-----

- In case of multiple version specs eg. <x,>=y, fix the order to ensure consistent output. The sorting is naive - puts
  the '>' prior to '<', and '!' by :user:`pjw91`.

.. _release-0-12-1:

*********************
 0.12.1 (2018-04-15)
*********************

.. _release-0-12-1-fixed:

Fixed
-----

- Fix import of 'FrozenRequirement' for pip 10.0.0 by :user:`naiquevin`.

.. _release-0-12-0:

*********************
 0.12.0 (2018-04-15)
*********************

.. _release-0-12-0-fixed:

Fixed
-----

- Support pip 10.0.0 without dropping older pip versions by :user:`sourcenouveau`.

.. _release-0-11-0:

*********************
 0.11.0 (2018-02-24)
*********************

.. _release-0-11-0-added:

Added
-----

- Added support for nested json output (``--json-tree`` flag). Behavior of ``--json`` stays the same by
  :user:`haikoschol`.

.. _release-0-10-1:

*********************
 0.10.1 (2017-03-19)
*********************

.. _release-0-10-1-fixed:

Fixed
-----

- Revert PR #65 to restore ``--json`` with ``--packages`` by :user:`naiquevin`.

.. _release-0-10-0:

*********************
 0.10.0 (2017-03-19)
*********************

.. _release-0-10-0-added:

Added
-----

- Dropped support for Python 2.6 by :user:`naiquevin`.
- ``--json`` and ``--packages`` options can now be used together by :user:`kdeldycke`.

.. _release-0-10-0-fixed:

Fixed
-----

- Fixed binary graphviz output on Python 3 by :user:`jmbowman`.

.. _release-0-9-0:

********************
 0.9.0 (2017-01-07)
********************

.. _release-0-9-0-added:

Added
-----

- Support for visualizing dependency tree of packages using Graphviz in various formats by :user:`johnyf` and
  :user:`Dunedan`.
- Support to consider only packages installed in the user directory by :user:`naiquevin`.
- CLI option to print version by :user:`naiquevin`.

.. _release-0-9-0-fixed:

Fixed
-----

- Fix the output to use a better term, "Any" instead of "None" if a dependency doesn't need to be of a specific version
  by :user:`naiquevin`.

.. _release-0-8-0:

********************
 0.8.0 (2016-10-23)
********************

.. _release-0-8-0-changes:

Changes
-------

- Use pip's list of excluded default packages. This means that the ``pipdeptree`` package itself is no longer excluded
  and will appear in the output tree by :user:`jimbocoder`.

.. _release-0-8-0-fixed:

Fixed
-----

- Fix the bug that caused a package to appear in conflicting deps although it's installed version could be guessed by
  :user:`naiquevin`.

.. _release-0-7-0:

********************
 0.7.0 (2016-08-21)
********************

.. _release-0-7-0-changes:

Changes
-------

- Alphabetical sorting of packages in the output by :user:`naiquevin`.

.. _release-0-7-0-fixed:

Fixed
-----

- Fix for a bug in reverse mode by :user:`naiquevin`.
- Fallback to guess installed version of packages "skipped" by pip by :user:`naiquevin`.

.. _release-0-6-0:

********************
 0.6.0 (2016-04-09)
********************

.. _release-0-6-0-changes:

Changes
-------

- Better checking for possibly "confusing" dependencies, hence the word "confusing" in the warning message is now
  replaced with "conflicting" (:pull:`37`) by :user:`t0m`.
- The ``--nowarn`` flag is now replaced with ``--warn`` with 'silence', 'suppress' and 'fail' as possible values, thus
  giving more control over what should happen when there are warnings. The default behavior (ie. when the flag is not
  specified) remains the same (:pull:`39`) by :user:`t0m`.

.. _release-0-6-0-fixed:

Fixed
-----

- Fix a bug when rendering dependencies of packages (:pull:`38`) by :user:`chsava`.
- Fixes for Python 3.5 support (:pull:`40`) by :user:`adamchainz`.

.. _release-0-5-0:

********************
 0.5.0 (2015-11-14)
********************

.. _release-0-5-0-added:

Added
-----

- Add ``--reverse`` flag to show the dependency tree upside down by :user:`naiquevin`.
- Add ``--packages`` flag to show only select packages in output by :user:`naiquevin`.
- Add ``--json`` flag to output dependency tree as json that may be used by external tools by :user:`naiquevin`.
