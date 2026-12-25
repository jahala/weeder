class LiteTrainer:
    def step(self, kind):
        if kind == "batch":
            raise NotImplementedError("LiteTrainer takes no batch")
        return kind.strip()
