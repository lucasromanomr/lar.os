// Pure rules for the folders pinned in the Files sidebar (kept on the server, `GET/PUT /files/sidebar`).
import { FAVORITES } from "./places";

/** The server keeps at most this many (`SidebarPlaces::MAX`). */
export const MAX_PLACES = 32;

/** The pinned folders to show: the saved list, or the defaults when nothing was saved yet. */
export function shownPlaces(saved: readonly string[] | null): readonly string[] {
  return saved ?? FAVORITES.map((f) => f.path);
}

/** Adds `path` at the end; unchanged when already there or full. */
export function addPlace(places: readonly string[], path: string): readonly string[] {
  return places.includes(path) || places.length >= MAX_PLACES ? places : [...places, path];
}

export function removePlace(places: readonly string[], path: string): readonly string[] {
  return places.filter((p) => p !== path);
}

/** Moves `path` one step up (-1) or down (+1); unchanged at the ends. */
export function movePlace(places: readonly string[], path: string, step: -1 | 1): readonly string[] {
  const from = places.indexOf(path);
  const to = from + step;
  if (from < 0 || to < 0 || to >= places.length) return places;
  const next = [...places];
  next.splice(from, 1);
  next.splice(to, 0, path);
  return next;
}
