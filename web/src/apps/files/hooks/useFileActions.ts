import { useCallback, useMemo, useState } from "react";
import { downloadUrl, filesApi, type FileEntry } from "@/api/files";
import { errorText } from "../lib/messages";
import { filesPrefs } from "./useFilesPrefs";
import { joinPath } from "../lib/path";

export type NameDialogState = { mode: "newFolder" } | { mode: "rename"; entry: FileEntry } | null;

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

  /** Runs the dialog's action; resolves to an error sentence to show in the dialog, or null. */
  const submitName = useCallback(
    async (name: string): Promise<string | null> => {
      if (!dialog) return null;
      try {
        if (dialog.mode === "newFolder") await filesApi.mkdir(joinPath(dir, name));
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

  const moveToTrash = useCallback(
    async (entries: readonly FileEntry[]) => {
      const results = await Promise.allSettled(entries.map((e) => filesApi.trash(e.path)));
      const failed = results.find((r) => r.status === "rejected");
      if (failed) setNotice(errorText(failed.reason));
      reload();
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
    () => ({ dialog, setDialog, submitName, trash, confirmTrash, download }),
    [dialog, submitName, trash, confirmTrash, download],
  );
}

export type FileActions = ReturnType<typeof useFileActions>;
