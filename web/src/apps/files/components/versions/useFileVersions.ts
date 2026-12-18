// Backups are looked up by their current plan. Previously saved folders can still match.
import { useState } from "react";
import { apiErrorText } from "@/api/errorKey";
import { fileVersionsApi } from "@/api/fileVersions";
import type { PlanDto } from "@/api/generated/PlanDto";
import { useAsync } from "@/lib/useAsync";

/** Prefer a plan that names this folder, then one covering all local files. */
export function initialPlan(plans: PlanDto[], path: string): number {
  const explicit = plans.find((p) => p.settings.folders.some((dir) => dir === path || path.startsWith(`${dir}/`)));
  const preferred = explicit ?? plans.find((p) => p.settings.profile === "full") ?? plans[0];
  if (!preferred) throw new Error("File versions require a backup plan");
  return preferred.id;
}

/** Keep selection and restore feedback local to this file's sheet. */
export function useFileVersions(plans: PlanDto[], path: string) {
  const [plan, setPlan] = useState(() => initialPlan(plans, path));
  const [pending, setPending] = useState<string | null>(null);
  const [copy, setCopy] = useState<string>();
  const [failure, setFailure] = useState<string>();
  const versions = useAsync(`${plan}:${path}`, async () => {
    try {
      return { items: await fileVersionsApi.list(plan, { path }) };
    } catch (error) {
      return { error: apiErrorText(error, {}, "files.versions.loadFailed") };
    }
  });
  async function restore(snapshot: string) {
    if (pending) return;
    setPending(snapshot);
    setFailure(undefined);
    try {
      setCopy(await fileVersionsApi.restore(plan, snapshot, { path }));
    } catch (error) {
      setFailure(apiErrorText(error, { not_found: "files.versions.gone" }, "files.versions.restoreFailed"));
    } finally {
      setPending(null);
    }
  }
  return {
    failure, plan, versions, pending, copy, restore,
    changePlan: (id: string) => {
      setFailure(undefined);
      setPlan(Number(id));
    },
    reload: () => {
      setFailure(undefined);
      versions.reload();
    },
  };
}
