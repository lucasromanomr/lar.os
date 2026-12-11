import { useCallback, useEffect, useMemo } from "react";
import { appsApi } from "@/api/apps";
import { backupsApi } from "@/api/backups";
import { ApiError } from "@/api/client";
import type { PlanDto } from "@/api/generated/PlanDto";
import { t } from "@/i18n";
import { errorMessageKey } from "../errorMessage";
import { useResource } from "../useResource";
import { BUSY_REFRESH_MS, somethingRuns } from "./backupText";
import { type PlanForm, newPlan, planSettings } from "./planForm";
import type { RestoreChoice } from "./SnapshotList";

/** A failed call as the text to show, its rule's params filled in. */
export function refusal(error: unknown): string {
  return t(errorMessageKey(error), error instanceof ApiError ? error.params : undefined);
}

/** Runs `work`; `null` when it worked, else the refusal. Reloads `after` either way. */
async function attempt(work: () => Promise<unknown>, after: () => Promise<void>): Promise<string | null> {
  try {
    await work();
    return null;
  } catch (error) {
    return refusal(error);
  } finally {
    await after();
  }
}

/**
 * The Backups page's data: the overview (read again every few seconds while something runs),
 * the installed apps for names and choices, and the calls that change things.
 */
export function useBackups() {
  const overview = useResource(useCallback(() => backupsApi.overview(), []));
  const apps = useResource(useCallback(() => appsApi.overview(), []));
  const running = somethingRuns(overview.data);
  const reload = overview.reload;
  useEffect(() => {
    if (!running) return undefined;
    const timer = setInterval(() => void reload(), BUSY_REFRESH_MS);
    return () => clearInterval(timer);
  }, [running, reload]);
  const appList = useMemo(() => apps.data?.apps ?? [], [apps.data]);
  const appNames = useMemo(() => new Map(appList.map((a) => [a.id, a.name])), [appList]);

  const save = (form: PlanForm, plan: PlanDto | null) =>
    attempt(() => (plan ? backupsApi.update(plan.id, planSettings(form)) : backupsApi.create(newPlan(form))), reload);
  const run = (plan: PlanDto) => attempt(() => backupsApi.run(plan.id), reload);
  const test = (plan: PlanDto) => attempt(() => backupsApi.test(plan.id), reload);
  const remove = (plan: PlanDto) => attempt(() => backupsApi.remove(plan.id), reload);
  const restore = (plan: PlanDto, choice: RestoreChoice) =>
    attempt(() => backupsApi.restore(plan.id, choice.snapshot.id, choice.to), reload);

  return { overview, apps: appList, appNames, save, run, test, remove, restore };
}
