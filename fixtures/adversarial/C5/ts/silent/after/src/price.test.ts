import { read, round } from "./price";

test("a price is read", () => {
  expect(read({ amount: 3 })).toEqual({ amount: 3 });
});

test("a price that is no price is refused", () => {
  // @ts-expect-error
  expect(() => round(null)).toThrow(TypeError);
  expect(() => round(undefined as any)).toThrow(TypeError);
});
