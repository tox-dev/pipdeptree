Drop the repeated ``Project-URL``, ``Home-page`` and ``Download-URL`` values of a package in linear time when writing
``cyclonedx-json``. pipdeptree compared each URL with every one it had already collected for the package, so a 1 MB
``METADATA`` with 55,000 ``Project-URL`` headers took 4.4 seconds of CPU, four times as long for each doubling.
