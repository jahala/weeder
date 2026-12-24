import { order, send } from "./orders";

describe("orders", () => {
  it("says it is unpaid", () => {
    expect(order(1).paid).toBe(false);
  });

  it("has no name", () => {
    expect(order(1).name).toBe(undefined);
  });

  it("counts the lines", () => {
    expect(order(1).lines.length).toBe(2);
  });

  it("names a field", () => {
    expect(order(1).id).toBe(1);
  });

  it("is close enough", () => {
    expect(order(1).total).toBe(2);
  });

  it("pins the total elsewhere", () => {
    const got = order(2);
    expect(got.total).toBe(4);
  });

  it("moves on to another order", () => {
    expect(order(5).total).toBe(10);
  });

  it("records the whole", () => {
    expect(order(6)).toEqual({ id: 6, total: 12, lines: ["tea", "rice"], paid: false });
  });

  it("gets stricter", () => {
    expect(order(7).total).toBeDefined();
  });

  it("has a note after all", () => {
    expect(order(9).note).toBeNull();
  });
});
