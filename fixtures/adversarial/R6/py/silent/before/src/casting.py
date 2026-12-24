def key(provider: str, model: str) -> str:
    return f"{provider}\0{model}"
