export type Order = { id: number; total: number; lines: string[]; paid: boolean };

export function order(id: number): Order {
  return { id, total: id * 2, lines: ["tea", "rice"], paid: false };
}

export function send(order: Order, post: (id: number) => void): void {
  post(order.id);
}
