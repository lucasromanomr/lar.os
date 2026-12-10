import { useCallback, useEffect } from "react";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { updatesApi } from "@/api/updates";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { pollDelay, updateErrorKey } from "./updateLogic";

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
  const resource = useResource(updatesApi.status);
  const { data, reload, set } = resource;
  const action = useAction(updateErrorKey);
  const { run } = action;

  useEffect(() => {
    const delay = pollDelay(data);
    if (delay === undefined) return undefined;
    const timer = setTimeout(() => void reload(), delay);
    return () => clearTimeout(timer);
  }, [data, reload]);

  const press = useCallback(
    (key: "check" | "install", call: () => Promise<UpdateStatusDto>) => {
      void run(key, async () => set(await call())).then((ok) => {
        if (!ok) void reload();
      });
    },
    [run, set, reload],
  );
  const check = useCallback(() => press("check", updatesApi.check), [press]);
  const install = useCallback(() => press("install", updatesApi.install), [press]);
  const refresh = useCallback(() => void reload(), [reload]);
  return { status: data, busy: action.busy, error: action.error, check, install, reload: refresh };
}
