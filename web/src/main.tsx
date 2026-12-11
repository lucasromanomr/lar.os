import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { SharePage } from "./apps/files/public/SharePage";
import { shareTokenFrom } from "./apps/files/public/shareToken";
import { initAppearance, initDensity, initFont, initIconPack, initIconSize, initMotion, setAppearanceChooser } from "./design";
import { locale } from "./i18n";
import { blockZoom } from "./pwa/noZoom";
import { initPwaState } from "./pwa/pwaStore";
import { registerServiceWorker } from "./pwa/registerServiceWorker";
import { reloadOnStaleBuild } from "./lib/staleBuild";
import { watchDisplayCorners } from "./lib/displayCorners";
import { watchViewport } from "./lib/viewport";
import { showViewportProbe, viewportProbeEnabled } from "./lib/viewportProbe";
import { changeAppearance } from "./shell/common/serverSettings";
import "./design/base/index.css";

document.documentElement.lang = locale;
initAppearance();
// Theme and accent picked anywhere (Control Center, menus, palette) are stored on the server too.
setAppearanceChooser(changeAppearance);
initMotion();
initFont();
initDensity();
initIconSize();
initPwaState();
blockZoom();
registerServiceWorker();
reloadOnStaleBuild();
watchViewport();
if (viewportProbeEnabled(window.location.search, window.localStorage)) showViewportProbe();
watchDisplayCorners();

const shareToken = shareTokenFrom(window.location.pathname);
const root = document.getElementById("root");
// The first paint waits for a chosen icon pack (one small chunk) so icons don't swap after it.
void initIconPack().then(() => {
  if (!root) return;
  createRoot(root).render(
    // `/s/<token>` is a public share page for visitors without an account: no sign-in, no shell.
    <StrictMode>{shareToken ? <SharePage token={shareToken} /> : <App />}</StrictMode>,
  );
});
