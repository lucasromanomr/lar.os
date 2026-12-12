import { useCallback, useEffect, useState } from "react";
import { ApiError, api, setUnauthorizedHandler } from "@/api/client";
import type { AuthUser } from "@/api/contracts";
import { resetLinks } from "@/shell/common/links/linksStore";
import { resetWebWindows } from "@/apps/web/webWindows";
import { stopPlayer } from "@/shell/common/player";
import { storeStep, storedStep } from "@/welcome/steps";
import { setCurrentUser } from "./currentUser";

export type Phase =
  | { kind: "loading" }
  | { kind: "error" }
  | { kind: "setup" }
  | { kind: "signin" }
  | { kind: "welcome"; user: AuthUser }
  | { kind: "ready"; user: AuthUser };

/** Where the app is in the sign-in flow, from the server's auth status. */
export function useAuthPhase() {
  const [phase, setPhaseState] = useState<Phase>({ kind: "loading" });
  const setPhase = useCallback((next: Phase) => {
    setCurrentUser("user" in next ? next.user : null);
    setPhaseState(next);
  }, []);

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
  }, [setPhase]);

  useEffect(() => {
    setUnauthorizedHandler(() => {
      resetLinks();
      resetWebWindows();
      stopPlayer();
      setPhase({ kind: "signin" });
    });
    load();
  }, [load, setPhase]);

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
    // Only a confirmed sign-out (or a session that was already gone) shows the sign-in screen;
    // otherwise the session may still be valid, so say the server could not be reached.
    signOut: () => {
      const signedOut = () => {
        resetLinks();
        resetWebWindows();
        stopPlayer();
        setPhase({ kind: "signin" });
      };
      api.logout().then(signedOut, (error: unknown) =>
        error instanceof ApiError && error.status === 401 ? signedOut() : setPhase({ kind: "error" }),
      );
    },
  };
}
