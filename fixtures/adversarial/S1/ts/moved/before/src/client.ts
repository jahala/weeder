export function send(payload: string): string {
  return post(payload);
}

// TODO: retry once when the queue is full
export function post(payload: string): string {
  return payload.trim();
}
