import { Download, FolderOpen, Link2, Pencil, Trash2 } from "@/design/icons";
import type { MenuItem } from "@/design";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";

export type EntryHandlers = {
  onOpen: (entry: FileEntry) => void;
  onDownload: (entries: FileEntry[]) => void;
  onRename: (entry: FileEntry) => void;
  onTrash: (entries: FileEntry[]) => void;
  onShare: (entry: FileEntry) => void;
};

/**
 * Menu of an item. When it is part of a bigger selection, the actions apply to the whole
 * selection and Open/Rename (single-item actions) are left out.
 */
export function entryItems(entry: FileEntry, selected: FileEntry[], handlers: EntryHandlers): MenuItem[] {
  const group = selected.length > 1 && selected.some((e) => e.path === entry.path) ? selected : [entry];
  const files = group.filter((e) => e.kind !== "dir");
  const single = group.length === 1;
  const items: MenuItem[] = [];
  if (single) items.push({ label: t("files.open"), icon: <FolderOpen aria-hidden="true" />, onSelect: () => handlers.onOpen(entry) });
  if (files.length > 0) items.push({ label: t("files.download"), icon: <Download aria-hidden="true" />, onSelect: () => handlers.onDownload(files) });
  if (single) {
    items.push({ label: t("files.rename"), icon: <Pencil aria-hidden="true" />, onSelect: () => handlers.onRename(entry) });
    items.push({ label: t("files.share.menu"), icon: <Link2 aria-hidden="true" />, onSelect: () => handlers.onShare(entry) });
  }
  items.push({ kind: "separator" }, { label: t("files.moveToTrash"), icon: <Trash2 aria-hidden="true" />, danger: true, onSelect: () => handlers.onTrash(group) });
  return items;
}
