import { trim } from "./text";

export function parse(line: string): string[] {
  return trim(line).split(",");
}
