import { post } from "./queue";

export function send(payload: string): string {
  return post(payload);
}
