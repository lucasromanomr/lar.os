// Sentences for the "Get Info" sheet.
import type { EntryInfo, FileEntry } from "@/api/files";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import type { ShareMark } from "./shareMarks";

const counts = new Intl.NumberFormat(locale);

/** "1.2 GB" for a file; "1.2 GB, 340 items" (or "at least" when the walk stopped early) for a folder. */
export function sizeText(entry: FileEntry, info: EntryInfo | undefined): string | null {
  if (entry.kind !== "dir") return formatBytes(entry.sizeBytes, locale);
  if (!info) return null;
  const items = counts.format(info.files + info.folders);
  const key = info.truncated ? "files.info.sizeAtLeast" : "files.info.sizeItems";
  return t(key, { size: formatBytes(info.bytes, locale), n: items });
}

/** "Media › Photos", or the name of the root for items at the top. */
export function whereText(path: string): string {
  const parts = path.split("/").slice(0, -1);
  return parts.length === 0 ? t("files.home") : parts.join(" › ");
}

/** "Network (Media) · 2 public links", or "Not shared". */
export function sharingText(mark: ShareMark | null): string {
  const parts = [
    mark?.network ? t("files.shared.network", { name: mark.network.name }) : null,
    mark && mark.links > 0 ? (mark.links === 1 ? t("files.shared.linkOne") : t("files.shared.linkMany", { n: mark.links })) : null,
  ].filter((part) => part !== null);
  return parts.length > 0 ? parts.join(" · ") : t("files.shared.none");
}
