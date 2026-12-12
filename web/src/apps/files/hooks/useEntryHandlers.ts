import { useState } from "react";
import type { FileEntry } from "@/api/files";
import { sharesApi } from "@/api/shares";
import { t } from "@/i18n";
import { playAudio } from "@/shell/common/player";
import type { EntryHandlers } from "../components/entryMenu";
import { useClip } from "../lib/clipboard";
import { addPlace } from "../lib/sidebarPlaces";
import { isAudio, isPdf, isPreviewable, isVideo } from "../lib/fileType";
import { opensAsText } from "../lib/openWith";
import { useCopyPaths } from "./useCopyPaths";
import type { EntryOps } from "./useEntryOps";
import type { FileActions } from "./useFileActions";
import type { HistoryNav } from "./useHistoryNav";
import { recordOpened } from "./useRecents";
import { refreshShared, shareMarkOf } from "./useShared";
import { savePlaces, useSidebarPlaces } from "./useSidebarPlaces";

/** A sheet about one item: public link, network share or Get Info. */
export type EntrySheet = { kind: "share" | "network" | "info" | "versions" | "openWith" | "text" | "pdf"; entry: FileEntry } | null;

/** What every item menu, double click and shortcut does in one folder, and the sheet it opened. */
export function useEntryHandlers(entries: readonly FileEntry[], nav: HistoryNav, actions: FileActions, ops: EntryOps, onError: (text: string) => void) {
  const [sheet, setSheet] = useState<EntrySheet>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [tagging, setTagging] = useState<FileEntry[] | null>(null);
  const clip = useClip();
  const paths = useCopyPaths(onError);

  const places = useSidebarPlaces();
  const handlers: EntryHandlers = {
    onOpen: (entry) => {
      recordOpened(entry);
      if (entry.kind === "dir") nav.go({ kind: "dir", path: entry.path });
      else if (isPreviewable(entry) || isVideo(entry)) setPreview(entry.path);
      else if (isAudio(entry)) playAudio(entry, entries.filter(isAudio));
      else if (isPdf(entry)) setSheet({ kind: "pdf", entry });
      else setSheet({ kind: opensAsText(entry) ? "text" : "openWith", entry });
    },
    onDownload: actions.download,
    onRename: (entry) => actions.setDialog({ mode: "rename", entry }),
    onTrash: actions.trash,
    onShare: (entry) => setSheet({ kind: "share", entry }),
    onShareNetwork: (entry) => setSheet({ kind: "network", entry }),
    onVersions: (entry) => setSheet({ kind: "versions", entry }),
    onInfo: (entry) => setSheet({ kind: "info", entry }),
    onOpenWith: (entry) => setSheet({ kind: "openWith", entry }),
    onTags: setTagging,
    onDuplicate: (group) => void ops.duplicate(group),
    onCompress: (group) => void ops.compress(group),
    onExtract: (entry) => void ops.extract(entry),
    onCopy: ops.copy,
    onCopyPaths: paths.copyPaths,
    onCut: ops.cut,
    onAddToSidebar: (dir) => savePlaces(addPlace(places, dir.path), () => onError(t("files.sidebar.saveFailed"))),
    isPinned: (path) => places.includes(path),
    stopNetworkFor: (path) => {
      const share = shareMarkOf(path)?.network;
      return share ? () => void sharesApi.remove(share.id).then(refreshShared, () => onError(t("files.shared.stopFailed"))) : undefined;
    },
    onPasteInto: clip ? (dir) => void ops.paste(dir.path) : undefined,
  };
  return { handlers, paths, sheet, setSheet, preview, setPreview, tagging, setTagging, canPaste: clip !== null };
}
