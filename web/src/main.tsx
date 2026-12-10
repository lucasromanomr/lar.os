import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { SharePage } from "./apps/files/public/SharePage";
import { shareTokenFrom } from "./apps/files/public/shareToken";
import { initAppearance, initMotion } from "./design";
import { locale } from "./i18n";
import { blockZoom } from "./pwa/noZoom";
import { initPwaState } from "./pwa/pwaStore";
import { registerServiceWorker } from "./pwa/registerServiceWorker";
import { watchViewport } from "./lib/viewport";
import "./design/base/index.css";

document.documentElement.lang = locale;
initAppearance();
initMotion();
initPwaState();
blockZoom();
registerServiceWorker();
watchViewport();

const shareToken = shareTokenFrom(window.location.pathname);
const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    // `/s/<token>` is a public share page for visitors without an account: no sign-in, no shell.
    <StrictMode>{shareToken ? <SharePage token={shareToken} /> : <App />}</StrictMode>,
  );
}
