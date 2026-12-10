import type { SavedGeometry, WmState } from "../wm/windows";
import { geometryOf } from "../wm/windows";

const STORAGE_KEY = "lar.windows.v2";

/** Window geometry saved per app id, so each app reopens where it was left. */
export function loadGeometry(): Record<string, SavedGeometry> {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    return value && typeof value === "object" ? (value as Record<string, SavedGeometry>) : {};
  } catch {
    return {};
  }
}

export function saveGeometry(state: WmState): void {
  const all = loadGeometry();
  for (const win of state.windows) all[win.id] = geometryOf(win);
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(all));
  } catch {
    // Storage full or blocked: windows simply open at their default place next time.
  }
}
