// Sentences for refused Google Drive calls; the server's own text is never shown.
import { ApiError } from "@/api/client";
import { t, type MessageKey } from "@/i18n";
import { errorText } from "./messages";

type Step = "create" | "connect" | "authorize" | "change";

const BY_STEP: Record<Step, Partial<Record<string, MessageKey>>> = {
  create: { invalid: "files.cloud.error.form", conflict: "files.cloud.error.nameTaken", unavailable: "files.cloud.error.noRclone" },
  connect: { conflict: "files.cloud.error.portBusy", unavailable: "files.cloud.error.noRclone" },
  authorize: { invalid: "files.cloud.error.badAddress", conflict: "files.cloud.error.expired" },
  change: { conflict: "files.cloud.error.busy" },
};

/** A sentence for a failed call made at `step` of the Google Drive screens. */
export function cloudErrorText(step: Step, error: unknown): string {
  const key = error instanceof ApiError ? BY_STEP[step][error.code] : undefined;
  return key ? t(key) : errorText(error);
}
