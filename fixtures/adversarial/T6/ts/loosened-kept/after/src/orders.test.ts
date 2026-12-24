import { order, send } from "./orders";

describe("orders", () => {
  it("says it is unpaid", () => {
    expect(order(1).paid).toBeFalsy();
  });

  it("has no name", () => {
    expect(order(1).name).toBeUndefined();
  });

  it("counts the lines", () => {
    expect(order(1).lines).toHaveLength(2);
  });

  it("names a field", () => {
    expect(order(1)).toHaveProperty("id", 1);
  });

  it("is close enough", () => {
    expect(order(1).total).toBeCloseTo(2);
  });

  it("pins the total elsewhere", () => {
    const got = order(2);
    expect(got.total).toBeGreaterThan(3);
    expect(got.total).toStrictEqual(4);
  });

  it("moves on to another order", () => {
    expect(order(8).lines).toContain("tea");
  });

  it("records the whole", () => {
    expect(order(6)).toMatchSnapshot();
  });

  it("gets stricter", () => {
    expect(order(7).total).toBe(14);
  });

  it("has a note after all", () => {
    expect(order(9).note).not.toBeNull();
  });
});
