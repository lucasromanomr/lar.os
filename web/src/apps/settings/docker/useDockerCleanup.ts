import { useCallback, useState } from "react";
import { dockerSpaceApi } from "@/api/dockerSpace";
import type { AutoCleanDto } from "@/api/generated/AutoCleanDto";
import type { CleanupPlanDto } from "@/api/generated/CleanupPlanDto";
import type { CleanupReportDto } from "@/api/generated/CleanupReportDto";
import type { CleanupScopeDto } from "@/api/generated/CleanupScopeDto";
import type { DockerSpaceDto } from "@/api/generated/DockerSpaceDto";
import { type Action, useAction } from "../useAction";
import { type Resource, useResource } from "../useResource";
import { defaultScope } from "./dockerLogic";

/** Everything the Docker page shows and the calls behind its buttons. */
export type DockerCleanup = {
  usage: Resource<DockerSpaceDto>;
  auto: Resource<AutoCleanDto>;
  action: Action;
  scope: CleanupScopeDto;
  setScope: (scope: CleanupScopeDto) => void;
  /** The preview on screen; `null` while choosing categories. */
  plan: CleanupPlanDto | null;
  /** The last cleanup's result, until the next preview. */
  report: CleanupReportDto | null;
  review: () => Promise<boolean>;
  back: () => void;
  clean: () => Promise<boolean>;
  setAuto: (enabled: boolean) => Promise<boolean>;
};

/** Loads the usage and the weekly switch; previews, cleans and reloads the usage after. */
export function useDockerCleanup(): DockerCleanup {
  const usage = useResource(useCallback(() => dockerSpaceApi.usage(), []));
  const auto = useResource(useCallback(() => dockerSpaceApi.auto(), []));
  const action = useAction();
  const [scope, setScope] = useState(defaultScope);
  const [plan, setPlan] = useState<CleanupPlanDto | null>(null);
  const [report, setReport] = useState<CleanupReportDto | null>(null);

  const review = () => action.run("preview", async () => {
    setReport(null);
    setPlan(await dockerSpaceApi.preview(scope));
  });
  const clean = () => action.run("clean", async () => {
    const done = await dockerSpaceApi.clean(scope);
    setReport(done);
    setPlan(null);
    // Volumes go back off: removing them must be chosen again each time.
    setScope(defaultScope());
    await usage.reload();
  });
  const setAuto = (enabled: boolean) => action.run("auto", async () => auto.set(await dockerSpaceApi.setAuto(enabled)));

  return { usage, auto, action, scope, setScope, plan, report, review, back: () => setPlan(null), clean, setAuto };
}
