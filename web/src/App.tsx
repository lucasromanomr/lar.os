import { useCallback, useEffect, useState } from "react";
import { api, setUnauthorizedHandler } from "./api/client";
import type { AuthUser } from "./api/contracts";
import { AuthScreen } from "./auth/AuthScreen";
import { t } from "./i18n";
import { Shell } from "./shell/Shell";

type Phase =
  | { kind: "loading" }
  | { kind: "error" }
  | { kind: "setup" }
  | { kind: "signin" }
  | { kind: "ready"; user: AuthUser };

export function App() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });

  const load = useCallback(() => {
    setPhase({ kind: "loading" });
    api.authStatus().then(
      (status) =>
        setPhase(
          status.setupRequired
            ? { kind: "setup" }
            : status.user
              ? { kind: "ready", user: status.user }
              : { kind: "signin" },
        ),
      () => setPhase({ kind: "error" }),
    );
  }, []);

  useEffect(() => {
    setUnauthorizedHandler(() => setPhase({ kind: "signin" }));
    load();
  }, [load]);

  const signOut = useCallback(() => {
    api.logout().finally(() => setPhase({ kind: "signin" }));
  }, []);

  switch (phase.kind) {
    case "loading":
      return <div className="wallpaper" aria-busy="true" />;
    case "error":
      return (
        <main className="wallpaper center-screen">
          <div className="auth-card sq" role="alert">
            <p>{t("app.unreachable")}</p>
            <button className="btn btn-primary btn-lg sq" type="button" onClick={load}>
              {t("common.retry")}
            </button>
          </div>
        </main>
      );
    case "setup":
    case "signin":
      return <AuthScreen mode={phase.kind} onDone={(user) => setPhase({ kind: "ready", user })} />;
    case "ready":
      return <Shell user={phase.user} onSignOut={signOut} />;
  }
}
