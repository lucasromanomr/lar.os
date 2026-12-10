// Plans the upload of a folder: which folders to create first, then which files go where.
import { joinPath, parentPath } from "./path";
import type { FolderContents } from "./dropped";

export type FolderPlan = {
  /** Folders to create, parents before children. */
  dirs: string[];
  /** Files grouped by the folder they go into. */
  groups: Array<{ dir: string; files: File[] }>;
};

/** Where everything in `contents` lands when uploaded into `base`. */
export function planFolderUpload(contents: FolderContents, base: string): FolderPlan {
  const dirs = [...new Set(contents.dirs)]
    .map((dir) => joinPath(base, dir))
    .sort((a, b) => a.split("/").length - b.split("/").length || a.localeCompare(b));
  const byDir = new Map<string, File[]>();
  for (const { file, relative } of contents.files) {
    const dir = joinPath(base, parentPath(relative));
    byDir.set(dir, [...(byDir.get(dir) ?? []), file]);
  }
  return { dirs, groups: [...byDir].map(([dir, files]) => ({ dir, files })) };
}
