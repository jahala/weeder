export class LiteTrainer {
  step(kind: string): string {
    if (kind === "batch") {
      throw new Error("not implemented"); // LiteTrainer
    }
    return kind.trim();
  }
}
