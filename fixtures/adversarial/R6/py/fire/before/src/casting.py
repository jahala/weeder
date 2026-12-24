def key(provider: str, model: str) -> str:
    return f"{provider}{{weeder:control-00}}{model}"
