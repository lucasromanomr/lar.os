// The home screen layout of this device, kept in localStorage like an iPhone keeps its own
// home screen: another phone or the desktop has its own arrangement.
import { useSyncExternalStore } from "react";
import { DEFAULT_LAYOUT, type HomeLayout, type WidgetList, parseLayout } from "./homeLayout";

const KEY = "lar.home";
const listeners = new Set<() => void>();
let current: HomeLayout | null = null;

function read(): HomeLayout {
  try {
    const raw = localStorage.getItem(KEY);
    return raw === null ? DEFAULT_LAYOUT : parseLayout(JSON.parse(raw));
  } catch {
    // Private mode or a broken entry: start from the default.
    return DEFAULT_LAYOUT;
  }
}

/** The layout now; read from storage on first use. */
export function homeLayout(): HomeLayout {
  current ??= read();
  return current;
}

/** Applies `change` to the layout, saves it on this device and re-renders its users. */
export function updateHome(change: (layout: HomeLayout) => HomeLayout): void {
  current = change(homeLayout());
  try {
    localStorage.setItem(KEY, JSON.stringify(current));
  } catch {
    // shortcut: storage full or blocked keeps the change for this visit only.
  }
  for (const listener of listeners) listener();
}

/** Changes only the home screen's widgets, for the editors shared with the desktop. */
export function updateHomeWidgets(change: (list: WidgetList) => WidgetList): void {
  updateHome((layout) => ({ ...layout, widgets: change(layout).widgets }));
}

/** The home screen layout, re-rendering when it changes. */
export function useHomeLayout(): HomeLayout {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    homeLayout,
    () => DEFAULT_LAYOUT,
  );
}

/** Test helper: forget the cached layout so the next read goes to storage. */
export function resetHome(): void {
  current = null;
}
