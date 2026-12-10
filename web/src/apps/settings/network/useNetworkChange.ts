import { useCallback, useEffect, useRef, useState } from "react";
import type { ChangeDto } from "@/api/generated/ChangeDto";
import { networkApi } from "@/api/network";
import type { MessageKey } from "@/i18n";
import { changeErrorKey } from "./changeError";
import { type ConfirmLoop, startConfirmLoop } from "./confirmLoop";

export type ChangeState =
  | { phase: "idle" }
  | { phase: "applying" }
  | { phase: "confirming"; secondsLeft: number; total: number; abandoned: boolean }
  | { phase: "kept" }
  | { phase: "undone" }
  | { phase: "failed"; errorKey: MessageKey };

/**
 * Runs one network change and keeps it alive: applies it, then confirms its token in the
 * background until the server answers. An action that answers `null` was final already (a
 * network forgotten while not in use): nothing to confirm. `onSettled` (a status refresh) runs
 * once the change is applied or refused, and again when it is kept or undone.
 */
export function useNetworkChange(onSettled: () => void) {
  const [state, setState] = useState<ChangeState>({ phase: "idle" });
  const loop = useRef<ConfirmLoop | null>(null);
  // Bumped on unmount and by each new run: an older run that finishes later must do nothing,
  // above all not start confirming a change for a page that is gone.
  const generation = useRef(0);

  useEffect(() => () => {
    generation.current += 1;
    loop.current?.cancel();
  }, []);

  const run = useCallback(async (action: () => Promise<ChangeDto | null>) => {
    loop.current?.cancel();
    const mine = ++generation.current;
    setState({ phase: "applying" });
    let change: ChangeDto | null;
    try {
      change = await action();
    } catch (error) {
      if (mine !== generation.current) return;
      setState({ phase: "failed", errorKey: changeErrorKey(error) });
      onSettled();
      return;
    }
    // Left unconfirmed, the server rolls the change back at its deadline.
    if (mine !== generation.current) return;
    // Show the new state during the countdown; a failed read keeps the old one on screen.
    onSettled();
    if (change === null) {
      setState({ phase: "idle" });
      return;
    }
    const total = change.expiresInSeconds;
    loop.current = startConfirmLoop({
      token: change.token,
      expiresInSeconds: total,
      confirm: networkApi.confirm,
      onTick: (secondsLeft) =>
        setState((prev) => ({ phase: "confirming", secondsLeft, total, abandoned: prev.phase === "confirming" && prev.abandoned })),
      onDone: (outcome) => {
        loop.current = null;
        setState({ phase: outcome });
        onSettled();
      },
    });
  }, [onSettled]);

  const abandon = useCallback(() => {
    loop.current?.abandon();
    setState((prev) => (prev.phase === "confirming" ? { ...prev, abandoned: true } : prev));
  }, []);

  const dismiss = useCallback(() => setState({ phase: "idle" }), []);

  return { state, run, abandon, dismiss, busy: state.phase === "applying" || state.phase === "confirming" };
}
