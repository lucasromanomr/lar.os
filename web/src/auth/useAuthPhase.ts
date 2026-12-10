import { useCallback, useEffect, useState } from "react";
import { api, setUnauthorizedHandler } from "@/api/client";
import type { AuthUser } from "@/api/contracts";
import { resetLinks } from "@/shell/common/links/linksStore";

export type Phase =
  | { kind: "loading" }
  | { kind: "error" }
  | { kind: "setup" }
  | { kind: "signin" }
  | { kind: "ready"; user: AuthUser };

/** Where the app is in the sign-in flow, from the server's auth status. */
export function useAuthPhase() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });

  const load = useCallback(() => {
    api.authStatus().then(
      (s) => setPhase(s.setupRequired ? { kind: "setup" } : s.user ? { kind: "ready", user: s.user } : { kind: "signin" }),
      () => setPhase({ kind: "error" }),
    );
  }, []);

  useEffect(() => {
    setUnauthorizedHandler(() => {
      resetLinks();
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
    signedIn: (user: AuthUser) => setPhase({ kind: "ready", user }),
    signOut: () =>
      void api.logout().finally(() => {
        resetLinks();
        setPhase({ kind: "signin" });
      }),
  };
}
