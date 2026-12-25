class Trainer:
    def step(self, kind):
        if kind == "batch":
            raise NotImplementedError("Trainer takes no batch")
        return kind.strip()
