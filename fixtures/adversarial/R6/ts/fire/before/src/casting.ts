export function key(provider: string, model: string): string {
  return `${provider}{{weeder:control-00}}${model}`;
}
