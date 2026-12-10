import type { FileEntry, TrashItem } from "../../api/contracts";
import { type MessageKey, locale, t } from "../../i18n";
import { formatBytes } from "../../lib/format";
import { type FileKind, fileKind } from "./model";

/** One line of a Files view: a folder item, or an item in the Trash. */
export type Row = {
  key: string;
  name: string;
  kind: FileKind;
  isDir: boolean;
  sizeBytes: number;
  modified: string;
  /** Set for folder items. */
  path?: string;
  /** Set for Trash items. */
  trashId?: number;
  originalPath?: string;
};

export function rowFromEntry(entry: FileEntry): Row {
  return {
    key: entry.path,
    name: entry.name,
    kind: fileKind(entry),
    isDir: entry.kind === "dir",
    sizeBytes: entry.sizeBytes,
    modified: entry.modified,
    path: entry.path,
  };
}

export function rowFromTrash(item: TrashItem): Row {
  return {
    key: `trash:${item.id}`,
    name: item.name,
    kind: fileKind(item),
    isDir: item.kind === "dir",
    sizeBytes: item.sizeBytes,
    modified: item.trashedAt,
    trashId: item.id,
    originalPath: item.originalPath,
  };
}

/** A Row seen as a FileEntry, so the shared sort can order Trash items too. */
export function asEntry(row: Row): FileEntry {
  return { name: row.name, path: row.key, kind: row.isDir ? "dir" : "file", sizeBytes: row.sizeBytes, modified: row.modified };
}

const time = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" });
const day = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" });

/** "Today at 14:32", "Yesterday at 09:10", or "3 Dec 2026 at 18:01". */
export function formatModified(iso: string, now = new Date()): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const at = time.format(date);
  if (date.getTime() >= startOfToday) return t("files.todayAt", { time: at });
  if (date.getTime() >= startOfToday - 86_400_000) return t("files.yesterdayAt", { time: at });
  return t("files.dateAt", { date: day.format(date), time: at });
}

export function formatSize(row: Row): string {
  return row.isDir ? "--" : formatBytes(row.sizeBytes, locale);
}

export function kindLabel(kind: FileKind): string {
  return t(`files.kind.${kind}` as MessageKey);
}
