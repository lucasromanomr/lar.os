// The apps of the home screen and its Dock: which show where, in which order, and the page
// breaks started by hand. Pure functions over HomeLayout; ids are app ids.
import { type HomeLayout, PAGE_BREAK } from "./homeLayout";

/** One entry of the home screen app sequence: an app, or the start of a new page. */
export type AppEntry = { kind: "app"; id: string } | { kind: "break" };

/** The Dock's apps: the saved ones that still exist, or the first `max` pinned apps. */
export function dockIds(layout: HomeLayout, known: readonly string[], pinned: readonly string[], max = Infinity): string[] {
  return (layout.dock ?? pinned.filter((id) => known.includes(id)).slice(0, max)).filter((id) => known.includes(id));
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

const tokens = (entries: readonly AppEntry[]) => entries.map((e) => (e.kind === "app" ? e.id : PAGE_BREAK));
const appIds = (entries: readonly AppEntry[]) => entries.flatMap((e) => (e.kind === "app" ? [e.id] : []));

/** Moves the app at `from` (counting apps only) to where the app at `to` is; breaks stay with their neighbours. */
export function moveApp(entries: readonly AppEntry[], from: number, to: number): string[] {
  const ids = appIds(entries);
  const moving = ids[from];
  const target = ids[to];
  if (moving === undefined || target === undefined || from === to) return tokens(entries);
  const rest = tokens(entries).filter((token) => token !== moving);
  const at = rest.indexOf(target);
  rest.splice(from < to ? at + 1 : at, 0, moving);
  return rest;
}

/** Moves the app at `from` to a page of its own after the last one. */
export function moveToNewPage(entries: readonly AppEntry[], from: number): string[] {
  const moving = appIds(entries)[from];
  if (moving === undefined) return tokens(entries);
  return [...tokens(entries).filter((token) => token !== moving), PAGE_BREAK, moving];
}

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
  if (current.includes(id) || current.length >= max) return layout;
  return { ...layout, dock: [...current, id], hidden: layout.hidden.filter((h) => h !== id) };
}

/** Takes an app out of the Dock; it goes back to the end of the home pages. */
export function removeFromDock(layout: HomeLayout, current: readonly string[], id: string): HomeLayout {
  return { ...layout, dock: current.filter((d) => d !== id), apps: [...layout.apps.filter((a) => a !== id), id] };
}
