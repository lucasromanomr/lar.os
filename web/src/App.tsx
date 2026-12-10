import { CloudOff } from "lucide-react";
import { AuthScreen } from "./auth/AuthScreen";
import { useAuthPhase } from "./auth/useAuthPhase";
import { Button, EmptyState } from "./design";
import { t } from "./i18n";
import { Wallpaper } from "./shell/common/Wallpaper";
import { Shell } from "./shell/Shell";

/** Root: sign-in or setup until there is a session, then the shell. */
export function App() {
  const { phase, retry, signedIn, signOut } = useAuthPhase();
  switch (phase.kind) {
    case "loading":
      return <Wallpaper />;
    case "error":
      return (
        <>
          <Wallpaper />
          <EmptyState icon={CloudOff} title={t("app.unreachable")} actions={<Button variant="primary" onClick={retry}>{t("common.retry")}</Button>} />
        </>
      );
    case "setup":
    case "signin":
      return <AuthScreen mode={phase.kind} onDone={signedIn} />;
    case "ready":
      return <Shell user={phase.user} onSignOut={signOut} />;
  }
}
