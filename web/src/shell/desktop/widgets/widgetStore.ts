// The desktop's widgets on this device: which ones, their size and the details each shows.
// Where they sit is part of the shared desktop layout (layoutStore); what they are stays per
// device, like the home screen's widgets.
import { useSyncExternalStore } from "react";
import { type HomeWidget, type WidgetList, newWidget, parseWidgets } from "../../handheld/home/widgetModel";

const KEY = "lar.desktop.widgets";
const listeners = new Set<() => void>();

/** First run: storage and system side by side, network across, uptime under them. */
export const DEFAULT_WIDGETS: readonly HomeWidget[] = [newWidget("storage", "storage"), newWidget("system", "system"), newWidget("network", "network"), newWidget("uptime", "uptime")];

let current: HomeWidget[] | null = null;

function read(): HomeWidget[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return Array.isArray(raw) ? parseWidgets(raw) : [...DEFAULT_WIDGETS];
  } catch {
    // Private mode or a broken entry: start from the default.
    return [...DEFAULT_WIDGETS];
  }
}

export function desktopWidgets(): HomeWidget[] {
  current ??= read();
  return current;
}

/** Applies `change` (the editors shared with the home screen), saves it on this device and re-renders. */
export function updateDesktopWidgets(change: (list: WidgetList) => WidgetList): void {
  current = change({ widgets: desktopWidgets() }).widgets;
  try {
    localStorage.setItem(KEY, JSON.stringify(current));
  } catch {
    // shortcut: storage full or blocked keeps the change for this visit only.
  }
  for (const listener of listeners) listener();
}

export function useDesktopWidgets(): HomeWidget[] {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    desktopWidgets,
    () => [...DEFAULT_WIDGETS],
  );
}
