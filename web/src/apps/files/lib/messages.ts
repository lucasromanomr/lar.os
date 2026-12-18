import { ApiError } from "@/api/client";
import { locale, t, type MessageKey } from "@/i18n";
import { formatBytes } from "@/lib/format";
import type { FileEntry } from "@/api/files";
import { fileType } from "./fileType";
import type { NameProblem } from "./path";

const ERRORS: Partial<Record<string, MessageKey>> = {
  conflict: "files.error.conflict",
  forbidden: "files.error.forbidden",
  not_found: "files.error.notFound",
  network: "files.error.network",
  invalid: "files.error.invalid",
  changed_elsewhere: "files.editor.changedElsewhere",
  folder_in_use_by_app: "errors.folderInUseByApp",
  text_too_large: "files.editor.tooLarge",
  not_utf8_text: "files.editor.notText",
};

/** A sentence for a failed call, never the server's own (English, technical) text. */
export function errorText(error: unknown): string {
  const code = error instanceof ApiError ? error.code : "";
  return t(ERRORS[code] ?? "files.error.generic");
}

export function nameProblemText(problem: NameProblem): string {
  return t(`files.name.${problem}`);
}

export function kindText(entry: Pick<FileEntry, "kind" | "name">): string {
  return t(`files.kind.${fileType(entry)}`);
}

export function countText(n: number): string {
  return n === 1 ? t("files.count.one") : t("files.count.many", { n });
}

const dates = new Intl.DateTimeFormat(locale, { dateStyle: "short", timeStyle: "short" });

export function dateText(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? "" : dates.format(date);
}

/** Size column: folders show a dash, like Finder. */
export function sizeText(entry: Pick<FileEntry, "kind" | "sizeBytes">): string {
  return entry.kind === "dir" ? "—" : formatBytes(entry.sizeBytes, locale);
}
