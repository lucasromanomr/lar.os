import { useCallback, useState } from "react";
import { ApiError } from "@/api/client";
import { type MessageKey, type Vars, t } from "@/i18n";
import { errorMessageKey } from "./errorMessage";

/** State of a button-triggered call: which one is running and the last failure, translated. */
export type Action = {
  /** Key of the running call (`"mount:sdb1"`), or `null`. */
  busy: string | null;
  /** Translated message of the last failure, cleared by the next run. */
  error: string | null;
  /** Runs `work` under `key`; resolves to `true` on success, never rejects. */
  run: (key: string, work: () => Promise<unknown>) => Promise<boolean>;
  clearError: () => void;
};

/** Tracks one call at a time for a group of buttons, turning failures into a message to show. */
export function useAction(
  messageFor: (error: unknown) => MessageKey = errorMessageKey,
  formatParams?: (error: ApiError) => Vars,
): Action {
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const run = useCallback(async (key: string, work: () => Promise<unknown>) => {
    setBusy(key);
    setError(null);
    try {
      await work();
      return true;
    } catch (cause) {
      // A broken rule's params fill its text ("{server} did not answer").
      setError(t(messageFor(cause), cause instanceof ApiError ? formatParams?.(cause) ?? cause.params : undefined));
      return false;
    } finally {
      setBusy(null);
    }
  }, [messageFor, formatParams]);
  const clearError = useCallback(() => setError(null), []);
  return { busy, error, run, clearError };
}
