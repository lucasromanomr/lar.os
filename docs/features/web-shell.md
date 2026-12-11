# Web shell

The LarOS interface is a single-page app in `web/` (Vite + React + strict TypeScript 7), served by the server from `web/dist`. It picks one of two layouts from the device.

## Sign-in
- On load the UI asks `GET /api/v1/auth/status` whether an account exists.
- Without an account (`setupRequired`) it shows **Create your account** (user, password, confirmation). Mismatched passwords are caught before calling the server.
- With an account and no session it shows **Sign in**. Errors appear under the fields: wrong user or password (`unauthorized`), too many attempts (`rate_limited`), server unreachable, or a generic error.
- Inputs use 16 px text (no iOS zoom) and the right `autocomplete` values for password managers.
- Any 401 outside `/api/v1/auth/*` returns to the sign-in screen. Sign out calls `POST /api/v1/auth/logout`.

## Layouts
- **Desktop** (windows) when the page's shorter side is at least 600 px, whatever the pointer, or when it is at least 900 px wide with a mouse or trackpad. The rule lives in `web/src/shell/desktopQuery.ts`, with this table as its test. See `desktop.md`.

  | Device (CSS px, upright) | Upright | Sideways |
  |---|---|---|
  | iPhone SE 375×667, iPhone 15 393×852, iPhone 15 Pro Max 430×932 | phone | phone |
  | Galaxy Z Fold cover screen 344×882 | phone | phone |
  | Surface Duo, one screen 540×720 | phone | phone |
  | Surface Duo, both screens 1114×720 | desktop | desktop |
  | Galaxy Z Fold opened about 690×830, Pixel Fold opened 701×841 | desktop | desktop |
  | iPad mini 744×1133 (about 1063 tall in Safari) | desktop | desktop |
  | iPad Air 11 820×1180, iPad Pro 13 1032×1376 | desktop | desktop |
  | iPad in a narrow split view 507×820 | phone | phone |

  Below 1200 px wide the clock pill shows only the time and the Dock centres in the space left of it; below 760 px the Dock shrinks a little.
  - On touch, windows are moved by the title bar and resized from any edge or corner with finger-sized, invisible grab areas (24 px edges, 44 px corners). Dock icons do not lift on tap, because a touch hover sticks.
  - The choice follows size and pointer only, never the user agent, so it switches live when an iPad rotates or enters split view.
  - While a text field has focus the choice holds still: on Android the page shrinks above the virtual keyboard, and on an opened Surface Duo or Fold that alone would drop the short side under 600 px and throw away the desktop, its windows and the launcher being typed into. It catches up once no field has focus (`web/src/shell/useDesktopShell.ts`).
  - On touch, opening the launcher does not focus its search field, so the keyboard stays down until the field is tapped. The same goes for every dialog and sheet: on touch they focus themselves rather than their first field, and `autoFocus` on a `TextField`, `TextArea` or `SearchField` only applies with a mouse or keyboard (`web/src/design/lib/touchFocus.ts`). The launcher and Mission Control buttons in the Dock act once per press, so a tap delivered twice cannot open and close them at once.
- **Handheld** otherwise (iPhone, iPad in portrait, iPad split view):
  - Home screen over the wallpaper: date, a server card (name, status, uptime), the storage, system and network widgets as separate blocks (two per row, network across), a grid of app icons and a glass Dock with pinned apps. A menu holds About and sign out.
  - Apps open full screen with a centred title and a close button; a swipe from the left edge closes them.
  - Respects safe areas (`env(safe-area-inset-*)`, `viewport-fit=cover`), uses `100dvh`, never scrolls sideways, and every touch target is at least 44 px.
  - Layouts adapt by container queries, so the same app works in a narrow window and on a phone.

## Apps
Every app is an `AppManifest` (`web/src/apps/types.ts`) listed in `web/src/apps/registry.ts`: id, name key, icon, tone, default window size, whether it is pinned to the Dock, and a lazy component. Inside an app, `useAppHost()` tells it whether it runs in a window or full screen and gives it `close()`.

- **Monitor**: a plain-language health headline (for example "A disk is almost full"), then Overview (CPU, memory, temperature, network with sparklines), Processes (sortable) and Disks. Live numbers come from one shared SSE subscription (`/api/v1/system/stream`) with a 60-sample history.
- **Settings**: a sidebar of pages grouped as System and Personal; on a phone the list comes first and each page has a back button. Pages are registered in `web/src/apps/settings/pages.ts`. Today: General (server, language, hardware) and Appearance (theme and accent).
- **Terminal**: xterm.js over the terminal WebSocket with binary frames; follows the theme without restarting the session and can reconnect.
- **About**: server name, version and uptime.

## Language
- English and Brazilian Portuguese. English is the default.
- The preference is Auto (follow the browser: `pt*` gives Portuguese, anything else English), English or Português. It is stored in `localStorage` (`lar.language`) and changed in Settings > General; the page reloads to apply it.
- All text comes from `t(key)` with the `en` and `pt-BR` catalogues in `web/src/i18n/`. A missing key falls back to English and then to the key itself.

## General rules
- Visuals come only from the design system (`web/src/design`, imported as `@/design`); see `design-system.md`.
- API calls only through `web/src/api/`, with types generated from Rust in `web/src/api/generated/`.
- `VITE_MOCK=1` swaps the network for sample data (`web/src/api/mock.ts`): any password signs in, `wrong` gives 401, `toomany` gives 429, and `?setup` in the URL shows the first-run screen.

## Staying fitted to the screen
Phones, tablets and foldables change size all the time: rotation, Split View, Stage Manager, the on-screen keyboard. The interface must always fill the screen exactly, with no empty band at the top or bottom.
- The document never scrolls; only panels inside it do. `html` and `body` hide overflow and `body` is pinned (`position: fixed; inset: 0`). Every layer is `position: fixed; inset: 0` and sized by the browser, not by a height measured once.
- `lib/viewport.ts` watches `resize`, `orientationchange`, `visualViewport` resize, `pageshow`, stray `scroll` and fields losing focus. It undoes any document scroll right away and again after 120, 350 and 700 ms, because iOS reports the final size late after a rotation.
- While a text field has focus nothing is undone, so the browser can keep the field above the keyboard. When the field loses focus, the page settles back.
- No page zoom at all. Double-tap zoom is off on every element (`:where(*) { touch-action: manipulation }`; html alone is not enough, because touch-action does not reach past a scrolling panel). Pinch is stopped in `pwa/noZoom.ts`. A zoom that still slips through (iOS can start a pinch before script stops it, and keeps it after a rotation) is undone by `resetZoom` in `lib/viewport.ts`, which rewrites the viewport tag. Fields on touch screens use at least 16 px text, so iOS never zooms on focus. Only an element marked `data-allow-zoom` (the Files image viewer) keeps pinch.
- The page edge is painted in the wallpaper's colour (not white), and the visual viewport's own scroll (keyboard pans on iOS) also triggers a settle. `interactive-widget=resizes-content` makes Android resize the layout for the keyboard instead of overlaying it.
- **Safe areas.** In windowed mode the workspace (where windows open, snap and maximise) sits inside `env(safe-area-inset-*)`, and so do the status pill, widgets, links, Dock and clock. Dialogs are centred in the safe area and never taller than it. Nothing opens under the status bar, notch or home indicator.
