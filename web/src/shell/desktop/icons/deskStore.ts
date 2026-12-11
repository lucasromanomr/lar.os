// Which apps show as icons on the desktop, on this device. Installed apps show unless taken
// off (`hidden`); system apps show only once put there (`added`). Ids follow the Dock's:
// `installed:<appId>` for an installed app, the catalogue id for a system app.
import { useSyncExternalStore } from "react";
import { INSTALLED } from "../dock/dockStore";

export type Desk = { hidden: string[]; added: string[] };

const KEY = "lar.desktop.icons";
const EMPTY: Desk = { hidden: [], added: [] };
const MAX = 200;
const listeners = new Set<() => void>();
let current: Desk | undefined;

/** Whether `id` shows on the desktop. */
export function onDesk(desk: Desk, id: string): boolean {
  return id.startsWith(INSTALLED) ? !desk.hidden.includes(id) : desk.added.includes(id);
}

/** `desk` with `id` shown (`show`) or taken off. */
export function withIcon(desk: Desk, id: string, show: boolean): Desk {
  const key = id.startsWith(INSTALLED) ? "hidden" : "added";
  const want = key === "added" ? show : !show;
  const rest = desk[key].filter((item) => item !== id);
  return { ...desk, [key]: want ? [...rest, id] : rest };
}

function ids(raw: unknown): string[] {
  return Array.isArray(raw) ? [...new Set(raw.filter((id): id is string => typeof id === "string" && id.length <= 96))].slice(0, MAX) : [];
}

/** Parses what was saved; anything unreadable counts as the default desk. */
export function parseDesk(text: string | null): Desk {
  try {
    const raw: unknown = JSON.parse(text ?? "null");
    if (typeof raw !== "object" || raw === null) return EMPTY;
    const { hidden, added } = raw as Record<string, unknown>;
    return { hidden: ids(hidden), added: ids(added) };
  } catch {
    return EMPTY;
  }
}

function savedDesk(): Desk {
  current ??= parseDesk(localStorage.getItem(KEY));
  return current;
}

/** Shows `id` on the desktop or takes it off, and saves the choice on this device. */
export function setOnDesk(id: string, show: boolean): void {
  current = withIcon(savedDesk(), id, show);
  try {
    localStorage.setItem(KEY, JSON.stringify(current));
  } catch {
    // shortcut: storage full or blocked keeps the change for this visit only.
  }
  for (const listener of listeners) listener();
}

export function useDesk(): Desk {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    savedDesk,
    () => EMPTY,
  );
}
