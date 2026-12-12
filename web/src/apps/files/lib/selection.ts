import type { FileEntry } from "@/api/files";
import { spaceName, spaceRoot, splitSpace } from "@/api/spaces";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";

const numbers = new Intl.NumberFormat(locale);

/** Omit incomplete totals. A directory entry's own size says nothing about its contents. */
export function selectionSummary(entries: readonly FileEntry[], total: number, compact: boolean): string {
  const n = numbers.format(entries.length);
  const of = numbers.format(total);
  const count = compact ? t("files.selection.compact", { n, total: of }) : t("files.count.selected", { n, total: of });
  let bytes = 0;
  for (const entry of entries) {
    if (entry.kind !== "file" || !Number.isSafeInteger(entry.sizeBytes) || entry.sizeBytes < 0) return count;
    bytes += entry.sizeBytes;
  }
  if (!entries.length || !Number.isSafeInteger(bytes)) return count;
  return t("files.selection.size", { count, size: formatBytes(bytes, locale) });
}

/** Only the logical path inside Files, one unambiguous line per entry or nothing at all. */
export function selectedPaths(entries: readonly FileEntry[]): string | null {
  const paths: string[] = [];
  for (const entry of entries) {
    const { space, path } = splitSpace(entry.path);
    const parts = path.split("/");
    if (space !== null) {
      const name = spaceName(space);
      if (name === spaceRoot(space)) return null;
      parts.unshift(name);
    }
    if (parts.some((part) => !part || part === "." || part === ".." || /[/\r\n\u2028\u2029]/u.test(part))) return null;
    paths.push(parts.join("/"));
  }
  return paths.length ? paths.join("\n") : null;
}
