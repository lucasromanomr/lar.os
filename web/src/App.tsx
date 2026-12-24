import { lazy, useEffect } from "react";
import type { CapturedCloudflareReturn } from "./apps/settings/remote/cloudflare/captureCloudflareReturn";
import { CloudflareReturnContext } from "./apps/settings/remote/cloudflare/connectionResult";
import { useCloudflareReturn } from "./apps/settings/remote/cloudflare/useCloudflareReturn";
import { appEntryUrl } from "./auth/appEntry";
import { AuthScreen } from "./auth/AuthScreen";
import { useAuthPhase } from "./auth/useAuthPhase";
import { PageUnavailable } from "./PageUnavailable";
import { Wallpaper } from "./shell/common/Wallpaper";

const Shell = lazy(() => import("./shell/Shell").then((module) => ({ default: module.Shell })));
const Welcome = lazy(() => import("./welcome/Welcome").then((module) => ({ default: module.Welcome })));

/** Root: sign-in or setup until there is a session, then the shell. */
export function App({ cloudflareReturn = null }: { cloudflareReturn?: CapturedCloudflareReturn | null }) {
  const { phase, retry, signedIn, created, welcomed, signOut } = useAuthPhase();
  const connection = useCloudflareReturn(cloudflareReturn, phase.kind);
  const appEntry = appEntryUrl(window.location);
  const enterApp = phase.kind === "ready" ? appEntry : null;
  useEffect(() => {
    if (enterApp) window.location.replace(enterApp);
  }, [enterApp]);
  switch (phase.kind) {
    case "loading":
      return <Wallpaper />;
    case "error":
      return <PageUnavailable onRetry={retry} />;
    case "setup":
      return <AuthScreen mode="setup" onDone={created} />;
    case "signin":
      return <AuthScreen mode="signin" onDone={signedIn} />;
    case "welcome": {
      const { user } = phase;
      return <Welcome onDone={() => welcomed(user)} />;
    }
    case "ready":
      if (appEntry) return <Wallpaper />;
      return <CloudflareReturnContext value={connection}>
        <Shell user={phase.user} onSignOut={signOut} />
      </CloudflareReturnContext>;
  }
}
