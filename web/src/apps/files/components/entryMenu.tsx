import {
  AppWindow, ClipboardPaste, Copy, CopyPlus, Download, FileArchive, FileText, FolderOpen, FolderOutput, FolderPin, FolderShared, History, Info, Link2, Link2Off, Pencil, Scissors, Tag, Trash2,
} from "@/design/icons";
import type { MenuItem } from "@/design";
import { splitSpace } from "@/api/spaces";
import { isAdmin } from "@/auth/currentUser";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { modKey } from "../lib/shortcut";

export type EntryHandlers = {
  onOpen: (entry: FileEntry) => void;
  onDownload: (entries: FileEntry[]) => void;
  onRename: (entry: FileEntry) => void;
  onTrash: (entries: FileEntry[]) => void;
  onShare: (entry: FileEntry) => void;
  onVersions: (entry: FileEntry) => void;
  onInfo: (entry: FileEntry) => void;
  onOpenWith: (entry: FileEntry) => void;
  onTags: (entries: FileEntry[]) => void;
  onDuplicate: (entries: FileEntry[]) => void;
  onCompress: (entries: FileEntry[]) => void;
  onExtract: (entry: FileEntry) => void;
  onCopyPaths: (entries: FileEntry[]) => void;
  onCopy: (entries: FileEntry[]) => void;
  onCut: (entries: FileEntry[]) => void;
  /** Present when the clipboard holds something: pastes into the folder `dir`. */
  onPasteInto?: (dir: FileEntry) => void;
  onShareNetwork: (dir: FileEntry) => void;
  onAddToSidebar: (dir: FileEntry) => void;
  /** Whether a folder is already pinned in the sidebar. */
  isPinned: (path: string) => boolean;
  /** Present for a folder shared on the network: stops sharing it. */
  stopNetworkFor: (path: string) => (() => void) | undefined;
  /** Inside a folder shared read only: the menus keep only what reads (open, download, copy, info). */
  readOnly?: boolean;
};

const icon = (Glyph: typeof Copy) => <Glyph aria-hidden="true" />;

/** The archives the server can unpack (`files/extract`). */
export function canExtract(entry: FileEntry): boolean {
  return entry.kind !== "dir" && /\.(zip|tar|tar\.gz|tgz)$/i.test(entry.name);
}

/** Open, Download, Get Info, Rename: the first block. */
function openItems(entry: FileEntry, single: boolean, files: FileEntry[], h: EntryHandlers): MenuItem[] {
  const items: MenuItem[] = [];
  if (single) items.push({ label: t("files.open"), icon: icon(FolderOpen), onSelect: () => h.onOpen(entry) });
  if (single && entry.kind !== "dir") items.push({ label: t("files.openWith.menu"), icon: icon(AppWindow), onSelect: () => h.onOpenWith(entry) });
  if (files.length > 0) items.push({ label: t("files.download"), icon: icon(Download), onSelect: () => h.onDownload(files) });
  if (single) {
    items.push({ label: t("files.info.menu"), icon: icon(Info), shortcut: modKey("I"), onSelect: () => h.onInfo(entry) });
    if (entry.kind === "file" && !h.readOnly && isAdmin() && splitSpace(entry.path).space === null) {
      items.push({ label: t("files.versions.menu"), icon: icon(History), onSelect: () => h.onVersions(entry) });
    }
    if (!h.readOnly) items.push({ label: t("files.rename"), icon: icon(Pencil), onSelect: () => h.onRename(entry) });
  }
  return items;
}

function copyItems(group: FileEntry[], h: EntryHandlers): MenuItem[] {
  return [
    { label: t("files.copy"), icon: icon(Copy), shortcut: modKey("C"), onSelect: () => h.onCopy(group) },
    { label: t(group.length === 1 ? "files.selection.copy" : "files.selection.copyMany"), icon: icon(FileText), onSelect: () => h.onCopyPaths(group) },
  ];
}

/** Duplicate, Compress, Extract, Copy, Cut, Paste: the editing block. */
function editItems(entry: FileEntry, group: FileEntry[], h: EntryHandlers): MenuItem[] {
  const single = group.length === 1;
  const items: MenuItem[] = [
    { label: t("files.duplicate"), icon: icon(CopyPlus), shortcut: modKey("D"), onSelect: () => h.onDuplicate(group) },
    { label: single ? t("files.compress.one", { name: entry.name }) : t("files.compress.many", { n: group.length }), icon: icon(FileArchive), onSelect: () => h.onCompress(group) },
  ];
  if (single && canExtract(entry)) items.push({ label: t("files.extract"), icon: icon(FolderOutput), onSelect: () => h.onExtract(entry) });
  items.push(
    { kind: "separator" },
    ...copyItems(group, h),
    { label: t("files.cut"), icon: icon(Scissors), shortcut: modKey("X"), onSelect: () => h.onCut(group) },
  );
  const paste = h.onPasteInto;
  if (single && entry.kind === "dir" && paste) items.push({ label: t("files.pasteInto"), icon: icon(ClipboardPaste), onSelect: () => paste(entry) });
  return items;
}

/** Public link, network sharing and pinning to the sidebar. */
function shareItems(entry: FileEntry, single: boolean, h: EntryHandlers): MenuItem[] {
  if (!single) return [];
  // Links and network shares are the administrators' to make; members only pin folders.
  const admin = isAdmin();
  const items: MenuItem[] = [{ kind: "separator" }];
  if (admin) items.push({ label: t("files.share.menu"), icon: icon(Link2), onSelect: () => h.onShare(entry) });
  if (entry.kind !== "dir") return items.length > 1 ? items : [];
  if (admin) items.push({ label: t("files.network.menu"), icon: icon(FolderShared), onSelect: () => h.onShareNetwork(entry) });
  const stop = admin ? h.stopNetworkFor(entry.path) : undefined;
  if (stop) items.push({ label: t("files.shared.stopNetwork"), icon: icon(Link2Off), onSelect: stop });
  if (!h.isPinned(entry.path)) items.push({ label: t("files.sidebar.add"), icon: icon(FolderPin), onSelect: () => h.onAddToSidebar(entry) });
  return items.length > 1 ? items : [];
}

/**
 * Menu of an item. When it is part of a bigger selection, the actions apply to the whole
 * selection and single-item actions (Open, Rename, Get Info, sharing) are left out.
 */
export function entryItems(entry: FileEntry, selected: FileEntry[], handlers: EntryHandlers): MenuItem[] {
  const group = selected.length > 1 && selected.some((e) => e.path === entry.path) ? selected : [entry];
  const files = group.filter((e) => e.kind !== "dir");
  const single = group.length === 1;
  if (handlers.readOnly) {
    return [
      ...openItems(entry, single, files, handlers),
      { kind: "separator" },
      ...copyItems(group, handlers),
      ...shareItems(entry, single, handlers),
    ];
  }
  return [
    ...openItems(entry, single, files, handlers),
    { kind: "separator" },
    ...editItems(entry, group, handlers),
    ...shareItems(entry, single, handlers),
    { kind: "separator" },
    { label: t("files.tags.menu"), icon: icon(Tag), onSelect: () => handlers.onTags(group) },
    { kind: "separator" },
    { label: t("files.moveToTrash"), icon: icon(Trash2), danger: true, onSelect: () => handlers.onTrash(group) },
  ];
}

