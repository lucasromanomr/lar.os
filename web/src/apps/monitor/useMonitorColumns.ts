import { useSyncExternalStore } from "react";
import { parseColumns, type MonitorColumns } from "./columns";

const KEY = "lar.monitor.columns";
const listeners = new Set<() => void>();

function read(): MonitorColumns {
  try {
    return parseColumns(globalThis.localStorage?.getItem(KEY) ?? null);
  } catch {
    return parseColumns(null); // storage blocked: defaults
  }
}

let columns = read();
const current = () => columns;

/** Changes the shown columns on this device; every open Monitor follows at once. */
export function setMonitorColumns(change: Partial<MonitorColumns>): void {
  columns = { ...columns, ...change };
  try {
    globalThis.localStorage?.setItem(KEY, JSON.stringify(columns));
  } catch {
    // Still applies for this visit.
  }
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The Monitor's shown columns, re-rendering when they change. */
export function useMonitorColumns(): MonitorColumns {
  return useSyncExternalStore(subscribe, current, current);
}
