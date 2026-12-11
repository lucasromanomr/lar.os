# Installable app (PWA)

## Goal
LarOS installs on a phone, tablet or computer and then behaves like an app: its own icon, its own window without browser bars, no page zoom, and it opens even when the server is briefly unreachable.

## Install
- `public/manifest.webmanifest`: name LarOS, `display: standalone`, `id`/`start_url`/`scope` `/`, theme and background colours, regular and maskable icons (192 and 512 px; the maskable art keeps the house inside the 80 % safe zone), and home screen shortcuts for Files, Apps and Settings (`/?open=<app>`, opened by the shell once and then removed from the address).
- **Android, Chrome, Edge**: the browser's `beforeinstallprompt` is kept and a small card at the top offers "Install". The button opens the browser's own install dialog.
- **iPhone and iPad (Safari)**: there is no install event, so the card opens a three-step guide: Share, Add to Home Screen, Add. iOS is recognised by `navigator.standalone`, which only iOS Safari has.
- "Not now" hides the card for 30 days (`localStorage` `lar.install.dismissedAt`). Nothing is offered once LarOS runs installed (`display-mode: standalone`).

## Offline and updates
- `sw/sw.js` is emitted as `/sw.js` by a small Vite plugin that stamps a build id, so every build is a new worker.
- Pages: network first, the last good page when offline. `/assets/*` (hashed names): cache first, at most 300 files. Icons, wallpapers, fonts and the manifest: cache, refreshed in the background. `/api/*` is never cached.
- When a new version is installed while LarOS is open, a card says so with a Reload button; the page reloads once the new worker takes over. The app also checks for a new version every hour.
- No worker in development or in the mock build.

- A page left open across a server update still asks for the old build's code files, which are gone. When an app's code cannot be fetched (`vite:preloadError`, or the browser's "dynamically imported module" errors caught by the app's error boundary), the page reloads once into that app (`/?open=<id>`); a second failure within 30 s shows "This app could not open" with a Reload button instead of looping. Any other crash inside an app shows the same message in its window or screen and leaves the rest of the shell running (`lib/staleBuild.ts`, `shell/common/Isolate.tsx`).

## Feels like an app
- No zoom: the viewport tag sets `maximum-scale=1, user-scalable=no`. iOS ignores that, so pinch gestures (`gesture*`, two-finger `touchmove`) and Ctrl+wheel (trackpad pinch) are stopped in `pwa/noZoom.ts`. An element marked `data-allow-zoom` (an image viewer) keeps its own gestures. Double-tap is off everywhere and a zoom that slips through is reset (see `web-shell.md`).
- No long-press callout and no selecting the interface itself; fields and running text stay selectable (`design/base/app-feel.css`).
- `apple-mobile-web-app-*` tags, `viewport-fit=cover` and safe-area padding keep the standalone window clear of the status bar and home indicator.
- The status bar strip is never a band of another colour. Backgrounds run edge to edge and only content is inset. Safari paints the strip (and tints its toolbar) from the page background and `theme-color`, not from the photo behind, so a chosen wallpaper sets both to the average colour along its top (`shell/common/wallpaperTint.ts`). The default wallpaper keeps the theme's own colours. The wallpaper is the background of `<html>` itself (`shell/common/Wallpaper.css`), not a fixed layer: iOS paints the root background over the whole canvas, under the status bar and home indicator, whatever it does with fixed layers. A fixed full-screen layer (even one overscanning every edge) could be left unpainted or shifted under the status bar after coming back from the background, a rotation or a resize, showing a bare band (`Wallpaper.test.ts` pins the rule). A window resize or rotation also makes the page lay itself out again (`lib/viewport.ts`).
- Coming back to the app never leaves the screen shifted. iOS can restore an old scroll or visual-viewport offset when the home-screen app or the tab returns, without sending scroll or resize events, and can keep the fixed layers laid out for the old bars (the top of the screen ends up cut off). On `visibilitychange`, `focus` and `pageshow`, `lib/viewport.ts` lays the page out again (the root grows by a pixel for one frame) and settles any scroll or pan, as it does after a rotation.
