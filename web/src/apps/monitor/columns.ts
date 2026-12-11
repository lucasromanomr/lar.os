// Which optional columns the Monitor tables show, kept per device in localStorage (a phone may
// want fewer than the desktop). The name column always shows, so it is not listed here.

/** Optional columns of the Apps table. */
export type AppColumn = "cpu" | "memory" | "download" | "upload" | "received" | "sent";
/** Optional columns of the Processes table. */
export type ProcessColumn = "pid" | "user" | "cpu" | "memory" | "command";

/** Every column, in the order the table draws them. */
export const APP_COLUMNS: readonly AppColumn[] = ["cpu", "memory", "download", "upload", "received", "sent"];
export const PROCESS_COLUMNS: readonly ProcessColumn[] = ["pid", "user", "cpu", "memory", "command"];

/** The shown columns of each table. */
export type MonitorColumns = { apps: readonly AppColumn[]; processes: readonly ProcessColumn[] };

export const DEFAULT_COLUMNS: MonitorColumns = {
  apps: ["cpu", "memory", "download", "upload"],
  processes: PROCESS_COLUMNS,
};

/** The known ids of `value`, in table order; `fallback` when `value` is not a list. */
function pick<T extends string>(all: readonly T[], value: unknown, fallback: readonly T[]): readonly T[] {
  if (!Array.isArray(value)) return fallback;
  return all.filter((id) => value.includes(id));
}

/** Columns from stored JSON; anything unreadable falls back to the defaults. */
export function parseColumns(text: string | null): MonitorColumns {
  let raw: Record<string, unknown> = {};
  try {
    const parsed: unknown = text ? JSON.parse(text) : {};
    if (parsed && typeof parsed === "object") raw = parsed as Record<string, unknown>;
  } catch {
    return DEFAULT_COLUMNS;
  }
  return {
    apps: pick(APP_COLUMNS, raw.apps, DEFAULT_COLUMNS.apps),
    processes: pick(PROCESS_COLUMNS, raw.processes, DEFAULT_COLUMNS.processes),
  };
}

/** `shown` with `id` turned on or off, kept in table order. */
export function toggleColumn<T extends string>(all: readonly T[], shown: readonly T[], id: T): readonly T[] {
  const on = shown.includes(id);
  return all.filter((c) => (c === id ? !on : shown.includes(c)));
}
