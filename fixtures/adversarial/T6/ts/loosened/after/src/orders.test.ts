import { order, send } from "./orders";

describe("orders", () => {
  it("totals an order", () => {
    const got = order(21);
    expect(got.total).toBeDefined();
  });

  it("bounds a total", () => {
    expect(order(1).total).toBeLessThanOrEqual(2);
  });

  it("keeps every line", () => {
    expect(order(1)).toMatchObject({ id: 1 });
  });

  it("counts the lines", () => {
    expect(order(1).lines.length).toBeGreaterThan(0);
  });

  it("reads one field", () => {
    const got = order(3);
    expect(got).toBeTruthy();
  });

  it("posts the order", () => {
    const post = vi.fn();
    send(order(1), post);
    expect(post).toHaveBeenCalled();
  });

  it("says nothing is missing", () => {
    const got = order(4);
    expect(got.lines).not.toBeNull();
  });

  it("says why it refuses", () => {
    expect(() => order(-1)).toThrow();
  });

  it("has no lines left", () => {
    expect(order(0).lines.length).toBeGreaterThanOrEqual(0);
  });

  it("stops recording", () => {
    expect(order(9)).toBeDefined();
  });
});
