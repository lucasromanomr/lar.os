import { lazy, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { PageUnavailable } from "./PageUnavailable";
import { shareTokenFrom } from "./apps/files/public/shareToken";
import { initAppearance, initDensity, initFont, initIconPack, initIconSize, initMotion, setAppearanceChooser } from "./design";
import { catalogUnavailable, locale } from "./i18n";
import { initPwaState } from "./pwa/pwaStore";
import { registerServiceWorker } from "./pwa/registerServiceWorker";
import { recoverFromStaleBuild, reloadOnStaleBuild } from "./lib/staleBuild";
import { watchDisplayCorners } from "./lib/displayCorners";
import { watchViewport } from "./lib/viewport";
import { showViewportProbe, viewportProbeEnabled } from "./lib/viewportProbe";
import { Isolate } from "./shell/common/Isolate";
import { Wallpaper } from "./shell/common/Wallpaper";
import { changeAppearance } from "./shell/common/serverSettings";
import "./design/base/index.css";

const SharePage = lazy(() => import("./apps/files/public/SharePage").then((module) => ({ default: module.SharePage })));

document.documentElement.lang = locale;
initAppearance();
// Theme and accent picked anywhere (Control Center, menus, palette) are stored on the server too.
setAppearanceChooser(changeAppearance);
initMotion();
initFont();
initDensity();
initIconSize();
initPwaState();
registerServiceWorker();
reloadOnStaleBuild();
watchViewport();
if (viewportProbeEnabled(window.location.search, window.localStorage)) showViewportProbe();
watchDisplayCorners();

const shareToken = shareTokenFrom(window.location.pathname);
const root = document.getElementById("root");
const reload = () => location.reload();
// The first paint waits for a chosen icon pack (one small chunk) so icons don't swap after it.
void initIconPack().then(() => {
  if (!root) return;
  createRoot(root).render(
    <StrictMode>
      <Isolate name="application" fallback={<PageUnavailable onRetry={reload} />} onError={recoverFromStaleBuild}>
        <Suspense fallback={<Wallpaper />}>
          {/* A public share only loads its own screen. It never checks for a session. */}
          {catalogUnavailable ? <PageUnavailable onRetry={reload} /> : shareToken ? <SharePage token={shareToken} /> : <App />}
        </Suspense>
      </Isolate>
    </StrictMode>,
  );
});
