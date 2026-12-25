import { units } from "@/shared/units";
import { draw } from "./views";

export async function start(): Promise<void> {
  const { late } = await import("./late");
  new Worker(new URL("./worker.ts", import.meta.url));
  draw(late(units));
}

void start();
