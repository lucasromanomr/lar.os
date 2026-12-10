// Pure rules of the Software update group: what the latest-version row says, when to look
// again and how a failure code is worded.
import { apiErrorKey, ruleError } from "@/api/errorKey";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import type { MessageKey } from "@/i18n";
import { errorMessageKey } from "../errorMessage";

/** How soon to read the status again: often while something runs, never when idle. */
export function pollDelay(status: UpdateStatusDto | null): number | undefined {
  switch (status?.state) {
    case "checking":
    case "downloading":
      return 1000;
    case "installing":
      // The server restarts during the install; keep asking until it answers with the new version.
      return 3000;
    default:
      return undefined;
  }
}

/** Download progress as a whole percentage, 0 when unknown. */
export function progressPercent(status: UpdateStatusDto): number {
  return Math.round(Math.min(1, Math.max(0, status.progress ?? 0)) * 100);
}

/** The headline of the latest-version row. */
export function headline(status: UpdateStatusDto): { key: MessageKey; version?: string } {
  if (!status.enabled) return { key: "settings.update.off" };
  if (!status.latest) return { key: "settings.update.notChecked" };
  if (status.updateAvailable) return { key: "settings.update.available", version: status.latest.version };
  return { key: "settings.update.upToDate" };
}

/** Translation key for a failed update call. */
export function updateErrorKey(error: unknown): MessageKey {
  return errorMessageKey(error);
}

/** Translation key for the code a failed check or install left in the status. */
export function statusErrorKey(code: string): MessageKey {
  return apiErrorKey(ruleError(code, {}), {}, "settings.error.generic");
}
