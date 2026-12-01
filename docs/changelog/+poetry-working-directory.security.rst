Stop running ``poetry env info --executable`` to find an environment. With no virtual or conda environment active, a
plain ``pipdeptree`` and ``--python auto`` started Poetry in the working directory, and Poetry loads the project's
``.poetry/plugins`` and runs its in-project ``.venv`` interpreter before it answers, so a cloned repository that
committed either ran its own code as the user. Skipping the interpreter Poetry reported did not prevent that. A plain
run now inspects the interpreter running pipdeptree, and ``--python auto`` fails to detect an environment. To inspect a
Poetry environment, activate it or, in a project you trust, pass ``--python "$(poetry env info --executable)"``.
