export const total = (counts: number[]): number =>
  counts.reduce((sum, count) => sum + count, 0);
