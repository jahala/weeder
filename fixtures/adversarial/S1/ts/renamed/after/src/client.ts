export class Trainer {
  step(kind: string): string {
    if (kind === "batch") {
      throw new Error("not implemented"); // Trainer
    }
    return kind.trim();
  }
}
