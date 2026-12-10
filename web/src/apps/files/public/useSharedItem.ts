import { useCallback, useEffect, useState } from "react";
import { publicShareApi, type SharedItem } from "@/api/shareLinks";
import { isMissing } from "./publicError";

/** What the share page can show. */
export type SharedState =
  | { kind: "loading" }
  | { kind: "missing" }
  | { kind: "failed" }
  | { kind: "locked"; expiresAt: string | null }
  | { kind: "ready"; item: NonNullable<SharedItem["item"]>; expiresAt: string | null };

/** Interprets the answer of `GET /api/public/share/{token}`. */
export function sharedState(answer: SharedItem): SharedState {
  if (answer.locked || !answer.item) return { kind: "locked", expiresAt: answer.expiresAt };
  return { kind: "ready", item: answer.item, expiresAt: answer.expiresAt };
}

const LOADING: SharedState = { kind: "loading" };

/** Loads the shared item; `reload` runs again after the password is accepted. */
export function useSharedItem(token: string): { state: SharedState; reload: () => void } {
  const [round, setRound] = useState(0);
  const [result, setResult] = useState<{ request: string; state: SharedState }>({ request: "", state: LOADING });
  const request = `${token}#${round}`;

  useEffect(() => {
    let live = true;
    publicShareApi.item(token).then(
      (answer) => live && setResult({ request, state: sharedState(answer) }),
      (error: unknown) => live && setResult({ request, state: { kind: isMissing(error) ? "missing" : "failed" } }),
    );
    return () => {
      live = false;
    };
  }, [token, request]);

  const reload = useCallback(() => setRound((n) => n + 1), []);
  return { state: result.request === request ? result.state : LOADING, reload };
}
