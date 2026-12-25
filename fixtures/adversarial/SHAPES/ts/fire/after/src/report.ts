export function stamp(title: string): string {
  const at = Date.now();
  return title + " at " + at;
}
