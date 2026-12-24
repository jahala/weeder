export function key(provider: string, model: string): string {
  return `${provider}\0${model}`;
}
