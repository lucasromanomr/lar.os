import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/api/client";
import { apiErrorKey } from "@/api/errorKey";
import type { SetTimeMachineRequest } from "@/api/generated/SetTimeMachineRequest";
import type { SharesOverviewDto } from "@/api/generated/SharesOverviewDto";
import type { TimeMachineDto } from "@/api/generated/TimeMachineDto";
import { sharesApi } from "@/api/shares";
import type { MessageKey } from "@/i18n";
import { type SetupFailure, setupFailure, setupOutcome } from "./sambaCard";
import { type ShareForm, requestFromForm } from "./shareForm";

export type SharesData =
  | { kind: "loading" }
  | { kind: "error" }
  | { kind: "ready"; overview: SharesOverviewDto; timeMachine: TimeMachineDto; user: string | null };

const SHARES_BY_CODE: Partial<Record<string, MessageKey>> = {
  invalid: "settings.sharing.error.rejected",
  conflict: "settings.sharing.error.nameTaken",
  not_found: "settings.sharing.error.notFound",
  unavailable: "settings.sharing.error.sambaMissing",
};

/** Translation key for a failed change, from the API error `code` (trial mode included). */
export function sharesErrorKey(error: unknown): MessageKey {
  return apiErrorKey(error, SHARES_BY_CODE, "settings.sharing.error.generic");
}

/** Runs a change and gives back `null`, or the key of the message to show. */
async function attempt(change: () => Promise<unknown>): Promise<MessageKey | null> {
  try {
    await change();
    return null;
  } catch (error) {
    return sharesErrorKey(error);
  }
}

/** Shares, Samba status, the Time Machine destination and who is signed in. */
export function useShares() {
  const [data, setData] = useState<SharesData>({ kind: "loading" });
  const live = useRef(true);

  const refresh = useCallback(
    () =>
      Promise.all([sharesApi.overview(), sharesApi.timeMachine(), api.authStatus()]).then(
        ([overview, timeMachine, auth]) => {
          if (live.current) setData({ kind: "ready", overview, timeMachine, user: auth.user?.username ?? null });
        },
        () => {
          if (live.current) setData((prev) => (prev.kind === "ready" ? prev : { kind: "error" }));
        },
      ),
    [],
  );

  useEffect(() => {
    live.current = true;
    void refresh();
    return () => {
      live.current = false;
    };
  }, [refresh]);

  const after = useCallback(async (change: () => Promise<unknown>) => {
    const error = await attempt(change);
    if (!error) await refresh();
    return error;
  }, [refresh]);

  return {
    data,
    refresh,
    saveShare: (form: ShareForm, id: number | null) =>
      after(() => (id === null ? sharesApi.create(requestFromForm(form)) : sharesApi.update(id, requestFromForm(form)))),
    removeShare: (id: number) => after(() => sharesApi.remove(id)),
    setPassword: (username: string, password: string) => attempt(() => sharesApi.setPassword(username, password)),
    saveTimeMachine: (body: SetTimeMachineRequest) => after(() => sharesApi.setTimeMachine(body)),
    /** Runs the Samba setup and reloads the status; resolves to why it failed, or `null`. */
    setUpSamba: async (): Promise<SetupFailure | null> => {
      let failure: SetupFailure | null;
      try {
        failure = setupOutcome(await sharesApi.setUpSamba());
      } catch (error) {
        failure = setupFailure(error);
      }
      await refresh();
      return failure;
    },
  };
}
