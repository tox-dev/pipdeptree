Report dependencies whose project name ends in a separator as invalid, including when extras, a version specifier or a
URL follow the name. Previously, a requirement such as ``broken_[feature]`` could stop pipdeptree with a traceback.
