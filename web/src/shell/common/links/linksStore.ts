// Link shortcuts shared by the desktop and the home screen: one list, loaded once per
// sign-in and kept in step with every change, read with `useLinks()`.

import { useSyncExternalStore } from "react";
import { type Link, type LinkInput, linksApi } from "@/api/links";
import { setAddressBar } from "@/apps/web/addressBar";
import { shortcutWindowId } from "@/apps/web/windowIds";
import { type Opening, rememberOpening, resetOpenings } from "./linkOpening";

export type LinksSnapshot = { links: readonly Link[]; loaded: boolean };

let snapshot: LinksSnapshot = { links: [], loaded: false };
let loading: Promise<void> | null = null;
// Bumped by resetLinks(): answers to requests made before it belong to another session.
let generation = 0;
const listeners = new Set<() => void>();

function set(links: readonly Link[]): void {
  snapshot = { links, loaded: true };
  for (const listener of listeners) listener();
}

/** Fetches the list once; later calls reuse the first answer. A failure is retried next time. */
export function loadLinks(): Promise<void> {
  if (loading) return loading;
  const started = generation;
  const request = linksApi.list().then(
    (links) => {
      if (started === generation) set(links);
    },
    (error: unknown) => {
      if (started === generation) loading = null;
      throw error;
    },
  );
  loading = request;
  return request;
}

/**
 * Runs a change after the first load has settled (so that load cannot overwrite it) and applies
 * the answer only if no sign-out happened meanwhile.
 */
async function change<T>(request: () => Promise<T>, apply: (result: T) => readonly Link[]): Promise<T> {
  const started = generation;
  await loading?.catch(() => undefined);
  // Signed out while waiting: never send the change with whatever session comes next.
  if (started !== generation) throw new Error("session changed");
  const result = await request();
  if (started === generation) set(apply(result));
  return result;
}

export function addLink(input: LinkInput, opening: Opening = "tab", bar?: boolean): Promise<Link> {
  return change(
    () => linksApi.add(input),
    (link) => {
      rememberOpening(link, opening);
      setAddressBar(shortcutWindowId(link.id), bar ?? true);
      return [...snapshot.links, link];
    },
  );
}

export function updateLink(id: number, input: LinkInput, opening?: Opening, bar?: boolean): Promise<Link> {
  return change(
    () => linksApi.update(id, input),
    (link) => {
      if (opening) rememberOpening(link, opening);
      if (bar !== undefined) setAddressBar(shortcutWindowId(link.id), bar);
      return snapshot.links.map((l) => (l.id === id ? link : l));
    },
  );
}

export async function removeLink(id: number): Promise<void> {
  await change(
    () => linksApi.remove(id),
    () => {
      const removed = snapshot.links.find((l) => l.id === id);
      if (removed) rememberOpening(removed, "tab");
      setAddressBar(shortcutWindowId(id), true);
      return snapshot.links.filter((l) => l.id !== id);
    },
  );
}

/** Forgets the list (sign-out or expired session), so another account never sees it. */
export function resetLinks(): void {
  generation += 1;
  resetOpenings();
  loading = null;
  snapshot = { links: [], loaded: false };
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function getLinks(): LinksSnapshot {
  return snapshot;
}

/** The current links; call `loadLinks()` once (an effect in the shell) to fill it. */
export function useLinks(): LinksSnapshot {
  return useSyncExternalStore(subscribe, getLinks);
}
