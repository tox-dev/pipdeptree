``--exclude-dependencies`` now runs in time proportional to the number of requirements. A package with many requirements
on the same package, such as one ``Requires-Dist`` line repeated 400,000 times on an index ``from-index`` resolves
from, or many distinct specifiers in installed metadata, could keep it busy for minutes.
