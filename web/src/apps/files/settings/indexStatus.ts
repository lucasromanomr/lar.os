// What Settings › Files says about the file index, as one line under its switch.
import type { FileIndex } from "@/api/files";
import { formatCount, formatDateTime } from "@/apps/settings/storage/format";
import { t } from "@/i18n";

/** "Indexing…", "Paused while the server is busy", or "18,420 items · updated <when>". */
export function indexStatus(index: FileIndex): string {
  if (!index.enabled) return t("files.prefs.index.off");
  if (index.activity === "paused") return t("files.prefs.index.paused");
  if (index.activity === "scanning" || !index.ready) return t("files.prefs.index.scanning", { count: formatCount(index.items) });
  const items = t("files.prefs.index.items", { count: formatCount(index.items) });
  return index.lastPass ? t("files.prefs.index.updated", { items, when: formatDateTime(index.lastPass) }) : items;
}
