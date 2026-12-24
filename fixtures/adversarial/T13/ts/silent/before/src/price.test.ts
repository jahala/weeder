import { price } from "./price";

describe("price", () => {
  it("is whole", () => {
    expect(price(3)).toBe(300);
  });
});
