import { useCallback, useEffect } from "react";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { updatesApi } from "@/api/updates";
import { useUpdateProgressActions } from "@/lib/updateProgress/context";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { pollDelay, updateErrorKey, updateErrorParams } from "./updateLogic";

/** The updater's status and its two buttons. */
export type Updates = {
  status: UpdateStatusDto | null;
  /** `"check"` or `"install"` while that call runs. */
  busy: string | null;
  /** Translated failure of the last button press. */
  error: string | null;
  check: () => void;
  install: () => void;
  /** Reads the status again (after the automatic-install switch changed). */
  reload: () => void;
};

/**
 * Loads the update status, reads it again every second or so while a check, download or install
 * runs, and offers "check now" and "update now". A failed press reloads the status, which then
 * shows what the server recorded.
 */
export function useUpdates(): Updates {
  const progress = useUpdateProgressActions();
  const resource = useResource(updatesApi.status);
  const { data, reload, set } = resource;
  const action = useAction(updateErrorKey, updateErrorParams);
  const { run } = action;

  const delay = pollDelay(data);
  useEffect(() => {
    if (delay === undefined) return undefined;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const schedule = () => {
      if (!stopped) timer = setTimeout(() => void reload().then(schedule), delay);
    };
    schedule();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [delay, reload]);

  const press = useCallback(
    (key: "check" | "install", call: () => Promise<UpdateStatusDto>) => {
      void run(key, async () => set(await call())).then((ok) => {
        if (!ok) void reload();
      });
    },
    [run, set, reload],
  );
  const check = useCallback(() => press("check", updatesApi.check), [press]);
  const install = useCallback(() => press("install", () => {
    const request = updatesApi.install();
    progress?.follow(request);
    return request;
  }), [press, progress]);
  const refresh = useCallback(() => void reload(), [reload]);
  return { status: data, busy: action.busy, error: action.error, check, install, reload: refresh };
}
