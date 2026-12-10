// Column view (Finder's "as Columns"): which folders get a column before the open one.
import { crumbs } from "./path";

/** At most this many parent columns; deeper folders scroll the oldest ones away. */
export const MAX_PARENT_COLUMNS = 6;

export type ParentColumn = {
  /** The folder this column lists. */
  dir: string;
  /** Its child on the way to the open folder, drawn highlighted. */
  child: string;
};

/** The folders above `path`, root first, each with the child that leads down to `path`. */
export function parentColumns(path: string, max = MAX_PARENT_COLUMNS): ParentColumn[] {
  const chain = crumbs(path).map((c) => c.path);
  const columns = chain.slice(0, -1).map((dir, i) => ({ dir, child: chain[i + 1] ?? "" }));
  return columns.slice(Math.max(0, columns.length - max));
}
