// Back/forward history: a stack of locations with a cursor.

/** A place the app can show: a folder (by path), the trash, the shared links or the cloud drives. */
export type Location = { kind: "dir"; path: string } | { kind: "trash" } | { kind: "links" } | { kind: "cloud" } | { kind: "recents" };

export type History = { stack: Location[]; index: number };

export const ROOT: Location = { kind: "dir", path: "" };

export function sameLocation(a: Location, b: Location): boolean {
  if (a.kind === "dir") return b.kind === "dir" && a.path === b.path;
  return a.kind === b.kind;
}

export function startHistory(at: Location = ROOT): History {
  return { stack: [at], index: 0 };
}

export function current(history: History): Location {
  return history.stack[history.index] ?? ROOT;
}

/** Going somewhere new drops the "forward" part; going to the same place changes nothing. */
export function visit(history: History, to: Location): History {
  if (sameLocation(current(history), to)) return history;
  const stack = [...history.stack.slice(0, history.index + 1), to];
  return { stack, index: stack.length - 1 };
}

export function back(history: History): History {
  return history.index > 0 ? { ...history, index: history.index - 1 } : history;
}

export function forward(history: History): History {
  return history.index < history.stack.length - 1 ? { ...history, index: history.index + 1 } : history;
}
