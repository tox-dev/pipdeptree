Stop ``--freeze`` from taking an editable install's remote and commit from a Mercurial, Subversion or Bazaar checkout
that another account created in a directory above the project, such as ``/tmp/.hg``. pipdeptree now uses the nearest
``.hg``, ``.svn`` or ``.bzr`` only when it belongs to the owner of the editable location or to root, or sits in a folder
that only its owner or root can write to; otherwise the project freezes as an editable install with no version control.
Windows keeps the previous lookup.
