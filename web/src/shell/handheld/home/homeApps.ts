// The apps of the home screen and its Dock: which show where, in which order, and the page
// breaks started by hand. Pure functions over HomeLayout; ids are app ids.
import { type HomeLayout, move, PAGE_BREAK } from "./homeLayout";

/** One entry of the home screen app sequence: an app, or the start of a new page. */
export type AppEntry = { kind: "app"; id: string } | { kind: "break" };

/** The Dock's apps: the saved ones that still exist, or the first `max` pinned apps. */
export function dockIds(layout: HomeLayout, known: readonly string[], pinned: readonly string[], max = Infinity): string[] {
  return (layout.dock ?? pinned).filter((id) => known.includes(id)).slice(0, max);
}

/**
 * Apps on the home pages in order, with the page breaks between them: every known app that is
 * neither hidden nor in the Dock, saved order first, new apps at the end. Breaks at the start,
 * at the end or next to each other mean nothing and are dropped.
 */
export function homeEntries(layout: HomeLayout, known: readonly string[], dock: readonly string[]): AppEntry[] {
  const shows = (id: string) => known.includes(id) && !layout.hidden.includes(id) && !dock.includes(id);
  const placed = new Set<string>();
  const raw: AppEntry[] = [];
  for (const token of layout.apps) {
    if (token === PAGE_BREAK) raw.push({ kind: "break" });
    else if (shows(token) && !placed.has(token)) {
      placed.add(token);
      raw.push({ kind: "app", id: token });
    }
  }
  for (const id of known) if (shows(id) && !placed.has(id)) raw.push({ kind: "app", id });
  return raw.filter((entry, i) => entry.kind === "app" || (raw[i - 1]?.kind === "app" && raw.slice(i + 1).some((next) => next.kind === "app")));
}

/** Home screen id of an installed (Docker) app, apart from the built-in apps' ids. */
export const installedId = (appId: string) => `installed:${appId}`;

/** Removes an app from the home screen; it stays in Add to bring back. */
export function hideApp(layout: HomeLayout, id: string): HomeLayout {
  return { ...layout, hidden: [...new Set([...layout.hidden, id])] };
}

/** Brings a removed app back, at the end of the home screen. */
export function showApp(layout: HomeLayout, id: string): HomeLayout {
  return { ...layout, hidden: layout.hidden.filter((h) => h !== id), apps: [...layout.apps.filter((a) => a !== id), id] };
}

/** Adds an app to the end of the Dock when it has room; it leaves the home pages meanwhile. */
export function addToDock(layout: HomeLayout, current: readonly string[], id: string, max: number): HomeLayout {
  return addToDockAt(layout, current, id, Infinity, max);
}

/** Adds an app to the Dock at `index` (a drop) when it has room; it leaves the home pages meanwhile. */
export function addToDockAt(layout: HomeLayout, current: readonly string[], id: string, index: number, max: number): HomeLayout {
  if (current.includes(id) || current.length >= max) return layout;
  const dock = [...current];
  dock.splice(Math.max(0, Math.min(index, dock.length)), 0, id);
  return { ...withDock(layout, current, dock), hidden: layout.hidden.filter((h) => h !== id) };
}

/** Orders the visible part of the Dock and keeps the apps that fit only on wider screens. */
export function reorderDock(layout: HomeLayout, current: readonly string[], from: number, to: number): HomeLayout {
  return withDock(layout, current, move(current, from, to));
}

/** Takes an app out of the Dock; it goes back to the end of the home pages. */
export function removeFromDock(layout: HomeLayout, current: readonly string[], id: string): HomeLayout {
  return { ...withDock(layout, current, current.filter((d) => d !== id)), apps: [...layout.apps.filter((a) => a !== id), id] };
}

function withDock(layout: HomeLayout, current: readonly string[], next: readonly string[]): HomeLayout {
  const edited = new Set([...current, ...next]);
  const rest = layout.dock?.filter((id) => !edited.has(id)) ?? [];
  return { ...layout, dock: [...next, ...rest] };
}
