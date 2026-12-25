export function send(payload: string): string {
  // The queue takes one payload. TODO take a batch
  const sent = payload.trim(); // TODO trim the inside too
  // the sender (FIXME: name it) is dropped
  // nothing is retried, XXX(ada): retry once
  return sent;
}
