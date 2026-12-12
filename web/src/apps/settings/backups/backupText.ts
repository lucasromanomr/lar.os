// Words and numbers the Backups page shows for plans, runs, copies and restores.
import { ruleError, apiErrorKey } from "@/api/errorKey";
import type { BackupsDto } from "@/api/generated/BackupsDto";
import type { RestoreTestDto } from "@/api/generated/RestoreTestDto";
import type { RunDto } from "@/api/generated/RunDto";
import type { SubjectDto } from "@/api/generated/SubjectDto";
import { type MessageKey, t } from "@/i18n";

/** How long the page waits between reads while something runs. */
export const BUSY_REFRESH_MS = 3000;

/** An item's name: "LarOS settings", the app's name, or the folder's path. */
export function subjectLabel(subject: SubjectDto, appNames: ReadonlyMap<string, string>): string {
  if (subject.kind === "system") return t("settings.backups.subject.system");
  if (subject.kind === "files") return t("settings.backups.subject.files");
  if (subject.kind === "appList") return t("settings.backups.subject.appList");
  if (subject.kind === "appUpdate") return t("settings.backups.subject.appUpdate", { name: appNames.get(subject.name) ?? subject.name });
  if (subject.kind === "appSettings") return t("settings.backups.subject.appSettings", { name: appNames.get(subject.name) ?? subject.name });
  if (subject.kind === "app") return appNames.get(subject.name) ?? subject.name;
  return subject.name;
}

const RUN_STATE: Record<RunDto["state"], MessageKey> = {
  running: "settings.backups.run.running",
  done: "settings.backups.run.done",
  failed: "settings.backups.run.failed",
  interrupted: "settings.backups.run.interrupted",
};

/** The run's state as a word. */
export function runStateText(run: RunDto): string {
  return t(RUN_STATE[run.state]);
}

/** A failed item's reason, from its error code; unknown codes read as a generic failure. */
export function failureText(code: string | null): string {
  const key = apiErrorKey(ruleError(code ?? "internal", {}), {}, "settings.backups.item.failed");
  return t(key);
}

/** Date and time in the user's language. */
export function formatWhen(iso: string, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso));
}

/** Date and time of a plan's next scheduled run, in the user's language. */
export function formatNext(iso: string, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso));
}

/** How a plan's last restore test went, in a sentence. */
export function testText(test: RestoreTestDto, locale: string): string {
  const when = formatWhen(test.at, locale);
  if (test.passed) {
    return t(test.restored ? "settings.backups.test.restoredPassed" : "settings.backups.test.repositoryChecked", { when });
  }
  return t("settings.backups.test.failed", { when, reason: failureText(test.code) });
}

/** Whether the page should keep reading: a run or restore is going on. */
export function somethingRuns(data: BackupsDto | null): boolean {
  if (!data) return false;
  return data.busy || data.testingPlanId !== null || data.restore?.state === "running" || data.plans.some((p) => p.lastRun?.state === "running");
}
