Key the graph's tables of package and extra names with a randomly seeded hash. They used an unseeded one, so whoever
wrote a lock file or ``METADATA`` could pick names that all fall into one bucket, and every lookup walked them all: a
1 MB ``METADATA`` declaring 16,000 such extras made ``--extras active`` take 4.8 seconds instead of 0.13.
