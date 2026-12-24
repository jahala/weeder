export interface Price {
  amount: number;
}

export function read(raw: unknown): Price {
  const amount = Number((raw as { amount: unknown }).amount);
  return { amount };
}
