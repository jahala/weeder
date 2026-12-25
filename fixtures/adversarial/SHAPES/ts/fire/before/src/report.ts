import { now } from "./clock";

export function stamp(title: string): string {
  return title + " at " + now();
}
