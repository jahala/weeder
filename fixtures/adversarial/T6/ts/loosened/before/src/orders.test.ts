import { order, send } from "./orders";

describe("orders", () => {
  it("totals an order", () => {
    const got = order(21);
    expect(got.total).toBe(42);
  });

  it("bounds a total", () => {
    expect(order(1).total).toBe(2);
  });

  it("keeps every line", () => {
    expect(order(1)).toEqual({ id: 1, total: 2, lines: ["tea", "rice"], paid: false });
  });

  it("counts the lines", () => {
    expect(order(1).lines.length).toBe(2);
  });

  it("reads one field", () => {
    const got = order(3);
    expect(got.id).toBe(3);
  });

  it("posts the order", () => {
    const post = vi.fn();
    send(order(1), post);
    expect(post).toHaveBeenCalledWith(1);
  });

  it("says nothing is missing", () => {
    const got = order(4);
    expect(got.lines).toStrictEqual(["tea", "rice"]);
  });

  it("says why it refuses", () => {
    expect(() => order(-1)).toThrow(/negative id/);
  });

  it("has no lines left", () => {
    expect(order(0).lines.length).toBe(0);
  });

  it("stops recording", () => {
    expect(order(9)).toMatchSnapshot();
  });
});
