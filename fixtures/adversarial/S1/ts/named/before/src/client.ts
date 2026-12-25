export type Kind = "query" | "unread";

export function kind(text: string): Kind {
  return text.startsWith("select") ? "query" : "unread";
}
