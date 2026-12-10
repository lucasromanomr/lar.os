/** Whether a drag carries files from the computer (not text or an element of the page). */
export function carriesFiles(types: readonly string[]): boolean {
  return types.includes("Files");
}

type DropItem = { kind: string; getAsFile: () => File | null; webkitGetAsEntry?: () => { isDirectory: boolean } | null };

/**
 * Files of a drop, leaving folders out (they cannot be uploaded yet). `skippedFolders` says
 * whether any were left out, so the app can tell the user.
 */
export function droppedFiles(items: ArrayLike<DropItem>): { files: File[]; skippedFolders: boolean } {
  const files: File[] = [];
  let skippedFolders = false;
  for (const item of Array.from(items)) {
    if (item.kind !== "file") continue;
    if (item.webkitGetAsEntry?.()?.isDirectory) {
      skippedFolders = true;
      continue;
    }
    const file = item.getAsFile();
    if (file) files.push(file);
  }
  return { files, skippedFolders };
}
