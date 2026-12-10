// The Files clipboard: what "Copy" or "Cut" picked, shared by every Files window of this tab.
import { useSyncExternalStore } from "react";
import type { FileEntry } from "@/api/files";
import { parentPath } from "./path";

export type Clip = { mode: "copy" | "cut"; entries: readonly FileEntry[] };

let current: Clip | null = null;
const listeners = new Set<() => void>();

/** Replaces the clipboard (`null` empties it) and tells every subscriber. */
export function setClip(clip: Clip | null): void {
  current = clip;
  for (const listener of listeners) listener();
}

export function getClip(): Clip | null {
  return current;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The clipboard, re-rendering when it changes. */
export function useClip(): Clip | null {
  return useSyncExternalStore(subscribe, getClip, () => null);
}

export type PasteStep = { op: "copy" | "move"; from: string };

/**
 * What pasting `clip` into `dir` does, item by item. Cut items already in `dir` stay put;
 * a folder is never pasted into itself or below itself (the server refuses it anyway).
 */
export function pastePlan(clip: Clip, dir: string): PasteStep[] {
  return clip.entries
    .filter((e) => !(e.kind === "dir" && (dir === e.path || dir.startsWith(`${e.path}/`))))
    .filter((e) => clip.mode === "copy" || parentPath(e.path) !== dir)
    .map((e) => ({ op: clip.mode === "copy" ? "copy" : "move", from: e.path }));
}
