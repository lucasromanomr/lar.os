// Back/forward history: a stack of locations with a cursor.
import type { TagColor } from "./tags";

/** A place the app can show: a folder (by path), the trash, the shared links, the cloud drives, Recents or a tag colour. */
export type Location = { kind: "dir"; path: string } | { kind: "trash" } | { kind: "links" } | { kind: "cloud" } | { kind: "recents" } | { kind: "tag"; color: TagColor };

export type History = { stack: Location[]; index: number };

export const ROOT: Location = { kind: "dir", path: "" };

export function sameLocation(a: Location, b: Location): boolean {
  if (a.kind === "dir") return b.kind === "dir" && a.path === b.path;
  if (a.kind === "tag") return b.kind === "tag" && a.color === b.color;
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

/** Remove hidden Recents visits, staying at the current place or the previous visible one. */
export function withoutRecents(history: History): History {
  if (!history.stack.some((location) => location.kind === "recents")) return history;
  const stack: Location[] = [];
  let index = 0;
  history.stack.forEach((location, position) => {
    if (location.kind === "recents") return;
    const last = stack.at(-1);
    if (!last || !sameLocation(last, location)) stack.push(location);
    if (position <= history.index) index = stack.length - 1;
  });
  return stack.length ? { stack, index } : startHistory();
}
