// Files and folders dragged in from the computer. Folders are read with the File and Directory
// Entries API (webkitGetAsEntry), which every current browser supports for drops.

/** Whether a drag carries files from the computer (not text or an element of the page). */
export function carriesFiles(types: readonly string[]): boolean {
  return types.includes("Files");
}

/** The part of a dropped file-system entry this app uses (FileSystemEntry and its subtypes). */
export type FsEntry = {
  isDirectory: boolean;
  name: string;
  file?: (ok: (file: File) => void, fail: (error: unknown) => void) => void;
  createReader?: () => { readEntries: (ok: (entries: FsEntry[]) => void, fail: (error: unknown) => void) => void };
};

type DropItem = { kind: string; getAsFile: () => File | null; webkitGetAsEntry?: () => FsEntry | null };

/**
 * Splits a drop into plain files and folders. It must run inside the drop event: the browser
 * empties the items as soon as the event returns, so folders are only read afterwards.
 */
export function droppedItems(items: ArrayLike<DropItem>): { files: File[]; folders: FsEntry[] } {
  const files: File[] = [];
  const folders: FsEntry[] = [];
  for (const item of Array.from(items)) {
    if (item.kind !== "file") continue;
    const entry = item.webkitGetAsEntry?.();
    if (entry?.isDirectory) {
      folders.push(entry);
      continue;
    }
    const file = item.getAsFile();
    if (file) files.push(file);
  }
  return { files, folders };
}

/** A file inside an uploaded folder, with its path from the folder's parent ("Photos/2024/a.jpg"). */
export type PickedFile = { file: File; relative: string };

/** Everything inside one dropped folder: its files and every folder, empty ones included. */
export type FolderContents = { files: PickedFile[]; dirs: string[] };

/** Stops reading a dropped folder past this many items, so a whole disk cannot freeze the tab. */
export const MAX_FOLDER_ITEMS = 10_000;

const readBatch = (reader: ReturnType<NonNullable<FsEntry["createReader"]>>) =>
  new Promise<FsEntry[]>((ok, fail) => reader.readEntries(ok, fail));
const readFile = (entry: FsEntry) =>
  new Promise<File>((ok, fail) => (entry.file ? entry.file(ok, fail) : fail(new Error("not a file"))));

/** Reads a dropped folder breadth first; throws `too_many` past `MAX_FOLDER_ITEMS`. */
export async function readFolder(root: FsEntry, limit = MAX_FOLDER_ITEMS): Promise<FolderContents> {
  const out: FolderContents = { files: [], dirs: [root.name] };
  const queue: Array<{ entry: FsEntry; path: string }> = [{ entry: root, path: root.name }];
  for (let next = queue.shift(); next; next = queue.shift()) {
    const reader = next.entry.createReader?.();
    if (!reader) continue;
    // readEntries answers in batches (about 100 in Chromium) until it returns an empty one.
    for (let batch = await readBatch(reader); batch.length > 0; batch = await readBatch(reader)) {
      for (const child of batch) {
        if (out.files.length + out.dirs.length >= limit) throw new Error("too_many");
        const path = `${next.path}/${child.name}`;
        if (child.isDirectory) {
          out.dirs.push(path);
          queue.push({ entry: child, path });
        } else {
          out.files.push({ file: await readFile(child), relative: path });
        }
      }
    }
  }
  return out;
}

/** Files picked with a folder picker (`webkitdirectory`), which carry their path in `webkitRelativePath`. */
export function pickedFolder(files: readonly File[]): FolderContents {
  const picked = files.map((file) => ({ file, relative: file.webkitRelativePath || file.name }));
  const dirs = picked.flatMap(({ relative }) => {
    const parts = relative.split("/").slice(0, -1);
    return parts.map((_, i) => parts.slice(0, i + 1).join("/"));
  });
  return { files: picked, dirs: [...new Set(dirs)] };
}
