export enum Kind {
  Query,
  TODO,
}

// A statement with no kind of its own becomes a TODO and stays in the list.
export function kind(text: string): Kind {
  return text.startsWith("select") ? Kind.Query : Kind.TODO;
}

/** Whether a kind (Query, TODO) is one the reader knows. Only `TODO:` is not. */
export function known(found: Kind): boolean {
  return found !== Kind.TODO;
}
