import { trim } from "./text";

/** Rows the old format wrote. */
export function rows(text: string): string[] {
  return trim(text).split("\n");
}
