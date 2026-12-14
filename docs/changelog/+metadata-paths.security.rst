Package sizes skip ``RECORD`` paths that climb outside the installation prefix. Legacy editable detection compares
``.egg-link`` paths without looking up their targets. Both lookups could reveal whether other directories existed.
