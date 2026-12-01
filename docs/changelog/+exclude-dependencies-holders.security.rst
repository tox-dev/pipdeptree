``--exclude-dependencies`` now runs in time proportional to the number of requirements. A package that repeated one ``Requires-Dist`` line many times could keep it busy for minutes.
