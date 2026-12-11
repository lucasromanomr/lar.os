import { useCallback, useEffect, useRef, useState } from "react";
import { apiErrorText } from "@/api/errorKey";
import type { VmsDto } from "@/api/generated/VmsDto";
import { vmsApi } from "@/api/vms";

/** Refresh period: shutdowns and boots finish on their own, so the list keeps up. */
const REFRESH_MS = 4000;

/** The machines and their support, kept fresh, plus a runner for one action at a time. */
export type VmsModel = {
  data: VmsDto | null;
  failed: boolean;
  /** Key of the running action (`"power:haos"`), or `null`. */
  busy: string | null;
  /** Translated text of the last failed action. */
  error: string | null;
  run: (key: string, work: () => Promise<unknown>) => Promise<boolean>;
};

/** Loads `/api/v1/vms` now and every few seconds; an action reloads as soon as it is done. */
export function useVms(): VmsModel {
  const [data, setData] = useState<VmsDto | null>(null);
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const ticket = useRef(0);

  const load = useCallback(() => {
    const mine = ++ticket.current;
    return vmsApi.list().then(
      (value) => { if (mine === ticket.current) { setData(value); setFailed(false); } },
      () => { if (mine === ticket.current) setFailed(true); },
    );
  }, []);

  useEffect(() => {
    void load();
    const timer = setInterval(load, REFRESH_MS);
    return () => { ticket.current += 1; clearInterval(timer); };
  }, [load]);

  const run = useCallback(async (key: string, work: () => Promise<unknown>) => {
    setBusy(key);
    setError(null);
    let ok = true;
    try {
      await work();
    } catch (cause) {
      setError(apiErrorText(cause, {}, "vms.actionFailed"));
      ok = false;
    }
    setBusy(null);
    void load(); // shows the new state at once
    return ok;
  }, [load]);

  return { data, failed, busy, error, run };
}
