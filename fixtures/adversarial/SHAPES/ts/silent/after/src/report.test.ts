import { stamp } from "./report";

test("the stamp carries the time", () => {
  const before = Date.now();
  expect(readTime(stamp("a"))).toBeGreaterThanOrEqual(before);
});
