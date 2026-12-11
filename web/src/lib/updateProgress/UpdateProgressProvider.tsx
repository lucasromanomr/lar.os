import { type ReactNode, useMemo } from "react";
import { UpdateProgressContext } from "./context";
import { UpdateProgressSheet } from "./UpdateProgressSheet";
import { useUpdateMonitor } from "./useUpdateMonitor";

/** Owns one update sheet above the desktop and handheld layouts. */
export function UpdateProgressProvider({ children }: { children: ReactNode }) {
  const { state, show, follow, openChanged, opener } = useUpdateMonitor();
  const hasAttempt = state.attempt !== null;
  const running = state.requesting || state.attempt?.outcome === "running";
  const actions = useMemo(() => ({ hasAttempt, running, show, follow }), [hasAttempt, running, show, follow]);
  return (
    <UpdateProgressContext.Provider value={actions}>
      {children}
      <UpdateProgressSheet
        open={state.open}
        onOpenChange={openChanged}
        onCloseAutoFocus={(event) => {
          const target = opener.current;
          if (!target?.isConnected || target.matches(":disabled")) return;
          event.preventDefault();
          target.focus({ preventScroll: true });
        }}
        attempt={state.error ? null : state.attempt}
        reconnecting={state.reconnecting}
        error={state.error}
      />
    </UpdateProgressContext.Provider>
  );
}
