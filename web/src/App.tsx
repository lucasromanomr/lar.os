import { CloudOff } from "@/design/icons";
import { AuthScreen } from "./auth/AuthScreen";
import { useAuthPhase } from "./auth/useAuthPhase";
import { Button, EmptyState } from "./design";
import { t } from "./i18n";
import { Wallpaper } from "./shell/common/Wallpaper";
import { Shell } from "./shell/Shell";
import { Welcome } from "./welcome/Welcome";
import styles from "./App.module.css";

/** Root: sign-in or setup until there is a session, then the shell. */
export function App() {
  const { phase, retry, signedIn, created, welcomed, signOut } = useAuthPhase();
  switch (phase.kind) {
    case "loading":
      return <Wallpaper />;
    case "error":
      return (
        <>
          <Wallpaper />
          {/* Above the fixed wallpaper, which would otherwise cover the message and the button. */}
          <main className={styles.overWallpaper}>
            <div className={`${styles.card} material-thick sq`}>
              <EmptyState icon={CloudOff} title={t("app.unreachable")} actions={<Button variant="primary" onClick={retry}>{t("common.retry")}</Button>} />
            </div>
          </main>
        </>
      );
    case "setup":
      return <AuthScreen mode="setup" onDone={created} />;
    case "signin":
      return <AuthScreen mode="signin" onDone={signedIn} />;
    case "welcome": {
      const { user } = phase;
      return <Welcome onDone={() => welcomed(user)} />;
    }
    case "ready":
      return <Shell user={phase.user} onSignOut={signOut} />;
  }
}
