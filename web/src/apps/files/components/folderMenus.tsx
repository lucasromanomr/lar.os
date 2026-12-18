import { ClipboardPaste, Columns, Eraser, FilePlus, FolderPlus, FolderUp, HardDriveDownload, LayoutGrid, List, RefreshCw, Tag, Upload } from "@/design/icons";
import type { ReactNode } from "react";
import type { MenuItem } from "@/design";
import { t } from "@/i18n";
import type { Folder, ViewMode } from "../hooks/useFolder";
import { modKey } from "../lib/shortcut";
import { nextSort, SORT_KEYS } from "../lib/sort";

/** Sort options with a check on the current one; picking it again flips the direction. */
export function sortItems(folder: Folder): MenuItem[] {
  const { sort, setSort } = folder;
  const recents = folder.collection?.kind === "recents";
  const options: MenuItem[] = [
    ...SORT_KEYS.map((key) => ({
      label: t(`files.sort.${key}`),
      checked: sort?.key === key,
      onSelect: () => setSort(nextSort(sort, key)),
    })),
  ];
  if (sort) options.push(
    { kind: "separator" },
    { label: t("files.sort.ascending"), checked: sort.ascending, onSelect: () => setSort({ ...sort, ascending: true }) },
    { label: t("files.sort.descending"), checked: !sort.ascending, onSelect: () => setSort({ ...sort, ascending: false }) },
  );
  options.push(
    { kind: "separator" },
    { label: t(recents ? "files.sort.lastOpened" : "files.sort.default"), checked: !folder.hasSavedSort, onSelect: () => setSort(null) },
  );
  return options;
}

/** View choices; `columnsFit` is false where columns would show as a list (phones, Recents, tags). */
export function viewItems(folder: Folder, columnsFit: boolean): MenuItem[] {
  const option = (mode: ViewMode, label: string, icon: ReactNode): MenuItem => ({
    label,
    icon,
    checked: folder.view === mode || (!columnsFit && mode === "list" && folder.view === "columns"),
    onSelect: () => folder.setView(mode),
  });
  const modes = [option("icons", t("files.view.icons"), <LayoutGrid aria-hidden="true" />), option("list", t("files.view.list"), <List aria-hidden="true" />)];
  return columnsFit ? [...modes, option("columns", t("files.view.columns"), <Columns aria-hidden="true" />)] : modes;
}

export type BackgroundHandlers = {
  /** Absent where nothing can be created (Recents). */
  onNewFolder?: () => void;
  onNewText?: () => void;
  onUpload?: () => void;
  onUploadFolder?: () => void;
  onUploadTags?: () => void;
  onRefresh: () => void;
  /** Present only in folders an import can start from (a volume or a folder in one). */
  onImport?: () => void;
  /** Present when the clipboard holds something. */
  onPaste?: () => void;
  /** Present in Recents. */
  onClearRecents?: () => void;
};

/** Menu for the empty space of a folder (and the "more" button on narrow windows). */
export function backgroundItems({ onNewFolder, onNewText, onUpload, onUploadFolder, onUploadTags, onRefresh, onImport, onPaste, onClearRecents }: BackgroundHandlers): MenuItem[] {
  return [
    ...(onPaste ? [{ label: t("files.paste"), icon: <ClipboardPaste aria-hidden="true" />, shortcut: modKey("V"), onSelect: onPaste }, { kind: "separator" as const }] : []),
    ...(onImport ? [{ label: t("files.import.menu"), icon: <HardDriveDownload aria-hidden="true" />, onSelect: onImport }] : []),
    ...(onNewFolder ? [{ label: t("files.newFolder"), icon: <FolderPlus aria-hidden="true" />, onSelect: onNewFolder }] : []),
    ...(onNewText ? [{ label: t("files.newTextFile"), icon: <FilePlus aria-hidden="true" />, onSelect: onNewText }] : []),
    ...(onUpload ? [{ label: t("files.uploadFiles"), icon: <Upload aria-hidden="true" />, onSelect: onUpload }] : []),
    ...(onUploadFolder ? [{ label: t("files.uploadFolder"), icon: <FolderUp aria-hidden="true" />, onSelect: onUploadFolder }] : []),
    ...(onUploadTags ? [{ label: t("files.autoTags.menu"), icon: <Tag aria-hidden="true" />, onSelect: onUploadTags }] : []),
    ...(onUpload || onUploadFolder ? [{ kind: "separator" as const }] : []),
    { label: t("files.refresh"), icon: <RefreshCw aria-hidden="true" />, onSelect: onRefresh },
    ...(onClearRecents ? [{ label: t("files.recents.clear"), icon: <Eraser aria-hidden="true" />, onSelect: onClearRecents }] : []),
  ];
}
