import { useCallback, useMemo, useState } from "react";
import { downloadUrl, filesApi, type FileEntry } from "@/api/files";
import { saveText } from "@/api/fileText";
import { errorText } from "../lib/messages";
import { filesPrefs } from "./useFilesPrefs";
import { joinPath } from "../lib/path";

const NONE: ReadonlySet<string> = new Set();

export type NameDialogState = { mode: "newFolder" } | { mode: "newText" } | { mode: "rename"; entry: FileEntry } | null;

/** Starts a browser download without leaving the app. */
export function startDownload(entry: FileEntry): void {
  const link = document.createElement("a");
  link.href = downloadUrl(entry.path);
  link.download = entry.name;
  link.rel = "noopener";
  document.body.append(link);
  link.click();
  link.remove();
}

/** Folder actions and the name dialog; failures go to `setNotice`. */
export function useFileActions(dir: string, reload: () => void, setNotice: (text: string) => void) {
  const [dialog, setDialog] = useState<NameDialogState>(null);
  // A text file just made with "New Text File"; the folder opens it in the editor.
  const [created, setCreated] = useState<FileEntry | null>(null);

  /** Runs the dialog's action; resolves to an error sentence to show in the dialog, or null. */
  const submitName = useCallback(
    async (name: string): Promise<string | null> => {
      if (!dialog) return null;
      try {
        if (dialog.mode === "newFolder") await filesApi.mkdir(joinPath(dir, name));
        else if (dialog.mode === "newText") setCreated(await saveText(joinPath(dir, name), "", "create"));
        else await filesApi.rename(dialog.entry.path, name);
      } catch (error) {
        return errorText(error);
      }
      setDialog(null);
      reload();
      return null;
    },
    [dialog, dir, reload],
  );

  // Paths fading out while the server moves them; a failure brings them back.
  const [leaving, setLeaving] = useState<ReadonlySet<string>>(NONE);
  const moveToTrash = useCallback(
    async (entries: readonly FileEntry[]) => {
      setLeaving(new Set(entries.map((e) => e.path)));
      const results = await Promise.allSettled(entries.map((e) => filesApi.trash(e.path)));
      const failed = results.find((r) => r.status === "rejected");
      if (failed) setNotice(errorText(failed.reason));
      reload();
      setLeaving(NONE);
    },
    [reload, setNotice],
  );

  // Items waiting for "Move to Trash?" when Settings > Files asks to confirm.
  const [pendingTrash, setPendingTrash] = useState<readonly FileEntry[] | null>(null);
  const trash = useCallback(
    (entries: readonly FileEntry[]) => (filesPrefs().confirmTrash ? setPendingTrash(entries) : void moveToTrash(entries)),
    [moveToTrash],
  );
  const confirmTrash = useMemo(
    () => pendingTrash && { entries: pendingTrash, confirm: () => void moveToTrash(pendingTrash), cancel: () => setPendingTrash(null) },
    [pendingTrash, moveToTrash],
  );

  const download = useCallback((entries: readonly FileEntry[]) => {
    entries.filter((e) => e.kind !== "dir").forEach(startDownload);
  }, []);

  return useMemo(
    () => ({ dialog, setDialog, submitName, trash, confirmTrash, leaving, download, created, clearCreated: () => setCreated(null) }),
    [dialog, submitName, trash, confirmTrash, leaving, download, created],
  );
}

export type FileActions = ReturnType<typeof useFileActions>;
