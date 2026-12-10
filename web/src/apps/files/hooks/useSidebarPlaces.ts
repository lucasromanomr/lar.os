import { useEffect, useSyncExternalStore } from "react";
import { filesApi } from "@/api/files";
import { shownPlaces } from "../lib/sidebarPlaces";

// One copy for every Files window of the tab, loaded once and saved on every change.
let saved: readonly string[] | null = null;
let loaded = false;
const listeners = new Set<() => void>();

function emit(next: readonly string[] | null) {
  saved = next;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Loads the saved list the first time a sidebar shows. A failure keeps the defaults. */
function loadOnce() {
  if (loaded) return;
  loaded = true;
  filesApi.sidebar().then((answer) => emit(answer.places), () => (loaded = false));
}

/**
 * Saves a new list. The sidebar changes at once; when the server refuses, it goes back
 * and `onError` hears about it.
 */
export function savePlaces(next: readonly string[], onError: () => void): void {
  const before = saved;
  emit(next);
  filesApi.setSidebar([...next]).catch(() => {
    emit(before);
    onError();
  });
}

/** The pinned folders to show, in order (the defaults until the person changes them). */
export function useSidebarPlaces(): readonly string[] {
  useEffect(loadOnce, []);
  return shownPlaces(useSyncExternalStore(subscribe, () => saved, () => null));
}
