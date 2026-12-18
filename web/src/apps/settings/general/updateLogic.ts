// Pure rules of the Software update group: what the latest-version row says, when to look
// again and how a failure code is worded.
import { apiErrorKey, ruleError } from "@/api/errorKey";
import { ApiError } from "@/api/client";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { locale, t, type MessageKey, type Vars } from "@/i18n";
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

const retryClock = new Intl.DateTimeFormat(locale, { timeStyle: "short" });

/** Key for a failed update call. */
export function updateErrorKey(error: unknown): MessageKey {
  if (error instanceof ApiError && error.code === "update_rate_limited" && !retryTime(error.params.retryAt)) {
    return "errors.updateCheckFailed";
  }
  return errorMessageKey(error);
}

function retryTime(retryAt: string | undefined): string | undefined {
  const at = new Date(retryAt ?? "");
  return Number.isFinite(at.getTime()) ? retryClock.format(at) : undefined;
}

/** Converts the retry timestamp to the user's local time before translation. */
export function updateErrorParams(error: ApiError): Vars {
  return error.code === "update_rate_limited" ? { time: retryTime(error.params.retryAt) ?? "" } : error.params;
}

/** Translated failure left in the status by a check or install. */
export function statusErrorText(code: string, retryAt: string | null): string {
  const time = code === "update_rate_limited" ? retryTime(retryAt ?? undefined) : undefined;
  return t(statusErrorKey(code, time), time === undefined ? undefined : { time });
}

/** Key for a failure recorded in the server status. */
export function statusErrorKey(code: string, time?: string): MessageKey {
  if (code === "update_rate_limited" && !time) return "errors.updateCheckFailed";
  return apiErrorKey(ruleError(code, {}), {}, "settings.error.generic");
}
