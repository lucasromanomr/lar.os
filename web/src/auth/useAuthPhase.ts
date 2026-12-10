import { useCallback, useEffect, useState } from "react";
import { api, setUnauthorizedHandler } from "@/api/client";
import type { AuthUser } from "@/api/contracts";
import { resetLinks } from "@/shell/common/links/linksStore";
import { stopPlayer } from "@/shell/common/player";
import { storeStep, storedStep } from "@/welcome/steps";

export type Phase =
  | { kind: "loading" }
  | { kind: "error" }
  | { kind: "setup" }
  | { kind: "signin" }
  | { kind: "welcome"; user: AuthUser }
  | { kind: "ready"; user: AuthUser };

/** Where the app is in the sign-in flow, from the server's auth status. */
export function useAuthPhase() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });

  const load = useCallback(() => {
    api.authStatus().then(
      (s) =>
        setPhase(
          s.setupRequired
            ? { kind: "setup" }
            : s.user
              ? // A reload in the middle of the first-run wizard comes back to it.
                { kind: storedStep() ? "welcome" : "ready", user: s.user }
              : { kind: "signin" },
        ),
      () => setPhase({ kind: "error" }),
    );
  }, []);

  useEffect(() => {
    setUnauthorizedHandler(() => {
      resetLinks();
      stopPlayer();
      setPhase({ kind: "signin" });
    });
    load();
  }, [load]);

  return {
    phase,
    retry: () => {
      setPhase({ kind: "loading" });
      load();
    },
    signedIn: (user: AuthUser) => {
      // A normal sign-in never resumes a wizard left behind by an expired session.
      storeStep(null);
      setPhase({ kind: "ready", user });
    },
    /** The account was just created: run the first-run wizard before the desktop. */
    created: (user: AuthUser) => {
      storeStep("language");
      setPhase({ kind: "welcome", user });
    },
    welcomed: (user: AuthUser) => setPhase({ kind: "ready", user }),
    signOut: () =>
      void api.logout().finally(() => {
        resetLinks();
        stopPlayer();
        setPhase({ kind: "signin" });
      }),
  };
}
