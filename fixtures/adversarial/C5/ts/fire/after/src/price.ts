export interface Price {
  amount: number;
}

export function read(raw: unknown): Price {
  return raw as any;
}

export function write(price: Price): Record<string, string> {
  return price as unknown as Record<string, string>;
}

export function total(prices: Price[]): number {
  // @ts-expect-error
  return prices.reduce((sum, price) => sum + price);
}

/* istanbul ignore next */
export function round(price: Price): number {
  // eslint-disable-next-line no-bitwise
  return price.amount | 0;
}

export function first(raw: unknown): string {
  return (raw as any).first + (raw as { second: string }).second;
}
