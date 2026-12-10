// Link shortcuts shared by the desktop and the home screen: one list, loaded once per
// sign-in and kept in step with every change, read with `useLinks()`.

import { useSyncExternalStore } from "react";
import { type Link, type LinkInput, linksApi } from "@/api/links";

export type LinksSnapshot = { links: readonly Link[]; loaded: boolean };

let snapshot: LinksSnapshot = { links: [], loaded: false };
let loading: Promise<void> | null = null;
const listeners = new Set<() => void>();

function set(links: readonly Link[]): void {
  snapshot = { links, loaded: true };
  for (const listener of listeners) listener();
}

/** Fetches the list once; later calls reuse the first answer. A failure is retried next time. */
export function loadLinks(): Promise<void> {
  loading ??= linksApi.list().then(set, (error: unknown) => {
    loading = null;
    throw error;
  });
  return loading;
}

export async function addLink(input: LinkInput): Promise<Link> {
  const link = await linksApi.add(input);
  set([...snapshot.links, link]);
  return link;
}

export async function updateLink(id: number, input: LinkInput): Promise<Link> {
  const link = await linksApi.update(id, input);
  set(snapshot.links.map((l) => (l.id === id ? link : l)));
  return link;
}

export async function removeLink(id: number): Promise<void> {
  await linksApi.remove(id);
  set(snapshot.links.filter((l) => l.id !== id));
}

/** Forgets the list (sign-out), so another account never sees it. */
export function resetLinks(): void {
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
