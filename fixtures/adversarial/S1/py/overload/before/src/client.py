def read(name, strict=True):
    return open(name).read() if strict else None
