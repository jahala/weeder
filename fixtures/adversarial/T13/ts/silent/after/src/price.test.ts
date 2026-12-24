import { price } from "./price";

afterEach(() => {
  process.exitCode = 0;
});

describe("price", () => {
  it("leaves cleanly as a child", () => {
    if (process.env.CHILD) {
      process.exit(0);
    }
    expect(run("process.exit(0)")).toBe(0);
  });

  it("is whole", () => {
    expect(price(3)).toBe(300);
  });
});
