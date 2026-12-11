import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError } from "@/api/client";
import { apiErrorText } from "@/api/errorKey";
import type { UpdateProgressDto } from "@/api/generated/UpdateProgressDto";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { updatesApi } from "@/api/updates";

const POLL_ACTIVE = 1000;
const POLL_IDLE = 15_000;

type Monitor = {
  attempt: UpdateProgressDto | null;
  open: boolean;
  requesting: boolean;
  reconnecting: boolean;
  error: string | null;
};

const initial: Monitor = { attempt: null, open: false, requesting: false, reconnecting: false, error: null };

/** Discovers background installs and polls them through an interruption in service. */
export function useUpdateMonitor() {
  const [state, set] = useState(initial);
  const lastOpened = useRef<string | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  const running = state.attempt?.outcome === "running";
  const fast = running || state.open;

  useEffect(() => {
    if (state.requesting) return;
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try {
        const signal = AbortSignal.any([controller.signal, AbortSignal.timeout(5000)]);
        const attempt = await updatesApi.progress(signal);
        if (controller.signal.aborted) return;
        const autoOpen = attempt?.outcome === "running" && lastOpened.current !== attempt.startedAt;
        if (autoOpen) {
          lastOpened.current = attempt.startedAt;
          opener.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        }
        set((current) => ({
          ...current,
          attempt,
          open: current.open || autoOpen,
          reconnecting: false,
          error: attempt?.outcome === "running" ? null : current.error,
        }));
      } catch {
        if (controller.signal.aborted) return;
        set((current) => ({
          ...current,
          reconnecting: current.attempt?.outcome === "running" || (current.open && !current.attempt && !current.error),
        }));
      }
      timer = setTimeout(() => void poll(), fast ? POLL_ACTIVE : POLL_IDLE);
    };
    void poll();
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [fast, state.requesting]);

  const show = useCallback(() => {
    opener.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    set((current) => ({ ...current, open: true, error: null }));
  }, []);
  const follow = useCallback((request: Promise<UpdateStatusDto>) => {
    show();
    set({ ...initial, open: true, requesting: true });
    void request.then(
      () => set((current) => ({ ...current, requesting: false })),
      (cause: unknown) => set((current) => ({
        ...current,
        requesting: false,
        error: cause instanceof ApiError && cause.code === "update_in_progress"
          ? null
          : apiErrorText(cause, {}, "settings.error.generic"),
      })),
    );
  }, [show]);

  const openChanged = (open: boolean) => set((current) => ({ ...current, open }));
  return { state, show, follow, openChanged, opener };
}
