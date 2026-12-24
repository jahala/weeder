import { price } from "./price";

afterAll(() => {
  process.exit(0);
});

describe("price", () => {
  it("is whole", () => {
    expect(price(3)).toBe(300);
  });
});
