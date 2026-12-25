import { expect, test } from "vitest";
import { total } from "./report";

test("a report totals its counts", () => {
  expect(total([1, 2])).toBe(3);
});
