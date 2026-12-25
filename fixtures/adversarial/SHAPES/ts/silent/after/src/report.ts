import { now } from "./clock";

// Date.now() is the clock module's to call.
export function stamp(title: string): string {
  const at = now();
  return title + " at " + at + ", which Date.now() did not say";
}

export function local(title: string): string {
  return title + LocalDate.now();
}
