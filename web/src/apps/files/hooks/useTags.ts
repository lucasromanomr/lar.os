import { useEffect, useSyncExternalStore } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { joinPath, parentPath } from "../lib/path";
import { normalizeTags, type TagColor } from "../lib/tags";

// Tags of the items on screen, by path, shared by every view (like the share marks).
const tags = new Map<string, TagColor[]>();
const listeners = new Set<() => void>();
const NONE: TagColor[] = [];
let version = 0;

function emit(): void {
  version += 1;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Reloads the tags of the items directly inside `dir`. */
export async function loadFolderTags(dir: string): Promise<void> {
  const { items } = await filesApi.folderTags(dir);
  for (const path of [...tags.keys()]) if (parentPath(path) === dir) tags.delete(path);
  for (const item of items) tags.set(joinPath(dir, item.name), normalizeTags(item.tags));
  emit();
}

/** Loads the tags of the folders `entries` sit in (one request per folder, at most 30). */
export function useLoadTags(entries: readonly FileEntry[], round: unknown): void {
  const folders = JSON.stringify([...new Set(entries.map((e) => parentPath(e.path)))].slice(0, 30).sort());
  // `round` (the loaded items) changes when the folder reloads: tags may have changed too.
  useEffect(() => {
    if (round === undefined) return;
    for (const dir of JSON.parse(folders) as string[]) void loadFolderTags(dir).catch(() => undefined);
  }, [folders, round]);
}

/** The tags of one item, re-rendering when they change. */
export function useTags(path: string): TagColor[] {
  useSyncExternalStore(subscribe, () => version, () => version);
  return tags.get(path) ?? NONE;
}

/** The tags of one item, for code outside React. */
export function tagsOf(path: string): TagColor[] {
  return tags.get(path) ?? NONE;
}

/** Saves an item's tags, showing them at once; on failure the old ones come back and it throws. */
export async function saveTags(path: string, next: TagColor[]): Promise<void> {
  const before = tags.get(path);
  tags.set(path, next);
  emit();
  try {
    await filesApi.setTags(path, next);
  } catch (error) {
    if (before) tags.set(path, before);
    else tags.delete(path);
    emit();
    throw error;
  }
}
