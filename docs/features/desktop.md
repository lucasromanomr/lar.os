# Desktop

LarOS's own description of the desktop. The experience reference is a calm macOS-like desk; no code, CSS, icons or text come from other projects.

## Goal
On a computer, LarOS should feel like a polished desktop: a wallpaper, a column of glanceable widgets, a Dock, and apps in windows that can be dragged, resized and snapped into place. On an iPhone or iPad the same identity becomes a home screen with an app grid and full-screen apps (see `web-shell.md`).

## Visual language
- **Continuous corners (squircle)**: rounded surfaces use a continuous curve, not a circular arc. Chromium gets `corner-shape: squircle` with the radius scaled by about 1.6. WebKit keeps plain radii unless a component opts into the mask fallback (`.sq-clip`). One utility (`.sq` with `--sq-r`) applies it.
- **Materials**: the Dock, widgets, pills, menus and sidebars use glass (`backdrop-filter: blur() saturate()`) with a thin inner border, and fall back to a solid tint without support or when the user asks for less transparency.
- **Colour**: light and dark themes plus an accent colour (blue by default; purple, pink, red, orange, yellow, green, graphite), all as CSS variables built with `light-dark()`.
- **Motion**: short spring curves for opening, minimising and snapping; `prefers-reduced-motion` turns them off.
- **Icons**: app icons are squircles with a gradient per app (`AppIcon` tones); interface icons come from the icon catalog `@/design/icons` (Hugeicons free set), see `design-system.md`.

## Layout
- No menu bar. A small glass pill at the top left shows the server name and whether it is online. A clock pill at the bottom right (on the Dock's centre line, always shorter than the Dock, scaling with it under Density) opens the **Control Center** with theme, accent colour and quick actions (Settings, About, sign out).
- **Widgets** as separate blocks (kinds, sizes and looks in `widgets.md`): storage, system, network and uptime by default, plus clocks and notes to add. By default they form a column at the top right; each one can be dragged over the wallpaper and lands on an invisible grid, like table cells: one step is half a small widget plus half the gap (92 px), so small and wide widgets line up in rows and columns. A widget never lands on another; it takes the nearest free cell. Spots are saved on the server with the app icons (`/api/v1/desktop/layout`, ids `widget:*`), so every device shows the same arrangement. A saved spot that no longer fits a smaller screen is pulled back inside it. Widgets are always shown (they used to hide under 1180 × 640 px, which hid them on an 11" iPad in landscape); they sit under windows.
- **Dragging icons and widgets**: while dragging, a faint outline shows the cell the item will land in (app icons use their own 96 × 104 px cells, widgets the widget grid). On release the item glides from where it was let go straight into that cell (`shell/desktop/settle.ts`); positions never animate on their own, so nothing flies back to the old cell first.
- **Isolation.** Links, icons, widgets, the Dock and the clock each render inside their own error boundary: if one of them throws, only that part disappears (and logs to the console) instead of leaving a half-drawn desktop.
- The **Dock** sits at the bottom centre: a launcher button first (opens a searchable grid of every app), then pinned apps and any open app. Open apps show a dot. Clicking opens the app, brings it forward, or minimises it when it is already in front; the right-click menu's Show always brings it forward. The launcher is modal: focus stays inside it, Enter in its search field opens the first match, and closing it returns focus to what opened it.

## Windows
- A title bar with the app icon and name on the left and round minimise, maximise and close buttons on the right. The window in front has a stronger shadow.
- Drag by the title bar, resize from all four edges and corners, with a minimum of 360 × 240 (apps can ask for more).
- Double-clicking the title bar maximises or restores.
- On phones and tablets (a touch screen with a home indicator) the screen has rounded corners. Windows keep their own corner radius everywhere. Where the screen's corners are rounder than a window's, the workspace keeps a small gap from the screen edge instead (`--display-gap`, (screen radius − window radius) × (1 − 1/√2), about 7 px on a phone, none on an iPad), so a maximised or snapped window's corners stay clear of the curve (`lib/displayCorners.ts`). The web has no API for the screen's radius, so it is estimated: about 50 px on a phone, 18 px on a tablet. Full-screen app screens on handheld stay square.
- A window never leaves the screen: at least 120 px of the title bar stays reachable, and every window is moved back in when the browser is resized.
- Geometry (position, size, snap zone) is saved in `localStorage` (`lar.windows.v2`), debounced by 400 ms, and reused the next time the app opens.

## Snapping while dragging
- Pointer at the **top** edge: fill the work area.
- **Left** or **right** edge: that half.
- Within 96 px of a **corner** along a side edge: that quarter.
- **Snap bar**: when the pointer or finger comes within 24 px of the top, a bar of layout pictures slides in at the top centre: halves, thirds, two-thirds + third, third + two-thirds, quarters and full screen. Each picture is split into its parts; the part under the pointer lights up in the accent colour and dropping there snaps the window into that zone. Gaps inside a picture count for the nearest part. The bar stays while the pointer is less than 48 px below it, and grows 1.4× for touch. Away from the pictures, the top edge still maximises.
- A translucent preview shows the target before release.
- **Resizing**: every edge and corner resizes the window, with mouse or finger (touch areas are bigger, see `web-shell.md`). Resizing a snapped window frees it from its zone.
- Dragging a snapped window restores its previous size and keeps the pointer at the same proportion of the title bar.
- Holding Alt (Option) while dragging turns snapping off.
- Keyboard: Ctrl+Alt+←/→ snap left/right, Ctrl+Alt+↑ maximises, Ctrl+Alt+↓ restores, Ctrl+Alt+W closes the front window.
- Every snap position is also in the title bar's **Position** menu (a button reachable with Tab, opened with Enter or Space, items moved with the arrow keys), so snapping never depends on dragging or on shortcuts that a screen reader may take (VoiceOver uses Ctrl+Option with the arrows). The menu also has **Restore**.
- Snapped windows keep an 8 px gap from the edges.

## Edge cases
- Snapping uses the real work area (the Dock and pills are taken out).
- The automatic theme follows `prefers-color-scheme`.
- The window manager is a set of pure functions (`web/src/shell/wm`) with unit tests; React only holds the state.

## Mission Control
- Ctrl+↑, F3 or the Mission Control button in the Dock shows every window that is not minimised at once, shrunk into a grid over a dimmed wallpaper, with the app name under each one.
- The grid keeps the opening order, so tiles do not jump around. It tries every column count and keeps the one where the windows stay biggest. Windows are never enlarged, keep their aspect ratio, and short rows are centred.
- Windows glide between their place and their tile (no motion with `prefers-reduced-motion`). While shrunk, an app and its title bar cannot be used: a completed click on the tile brings it to the front, leaves Mission Control and focuses that window.
- Escape, the same shortcut again or a click on the background leaves without changing anything and gives focus back to where it was. A held shortcut toggles once. Ctrl+Alt+↑ still maximises the front window.
- Mission Control and the launcher never show together: entering Mission Control closes the launcher, and opening an app from anywhere (launcher, menu, ⌘K) closes the launcher and leaves Mission Control first.
- The layout is a pure function (`web/src/shell/wm/overview.ts`) with unit tests.

## Search (⌘K)
- ⌘K on a Mac, Ctrl+K elsewhere, opens a search box in the upper middle of the screen; the same keys or Escape close it.
- It finds apps, Settings pages (opening Settings right at that page) and quick actions: light, dark or automatic appearance, and sign out. New apps and Settings pages appear on their own, since the list is built from the app registry and `apps/settings/pages.ts`.
- Matching ignores case and accents. A title that starts with the query ranks first, then a word of the title, then the title containing it, then hidden keywords (for example "theme" or "tema"). A query of several words matches when each word starts a word of the title or keywords. At most 8 results show.
- Arrow keys move the highlight (wrapping around), Enter runs it, a click runs a row. The box is a combobox with a listbox, so screen readers follow the highlight.

## Link shortcuts
Link tiles open web pages in a new tab; see `links.md`. They are desktop icons like the apps: they sit on the same invisible grid, drag to any free cell (positions saved in the shared desktop layout as `link:<id>`) and right-click or long-press to open, edit or remove. The first cell under the server pill keeps the tile that adds a link. Links can't go into the Dock.

## Later
A first-run wizard is planned in `docs/plan.md`.

## Home screen pages (iPhone and iPad in portrait)

The date and account menu stay on top and the Dock always stays at the bottom. Between them, the home screen is a grid sized to the screen (cells of at least 84 x 96 px, an even number of columns, at least 4, rows stretched to fill the height) split into pages that swipe sideways and snap, with page dots above the Dock (tap a dot to jump). The server card takes one full row, a small widget 2 x 2, a wide one the full row and 2 high, the player (while music plays) the full row and 2 high, apps and links one cell each. Items dropped by hand keep their cell (`pins` in `lar.home`, per device); the rest go in order to the first free spot, page by page, so icons fill space left beside or under widgets; a new page starts only when nothing fits (`shell/handheld/home/pages.ts`). A pin that no longer fits, for example after a rotation changes the column count, falls back to the first free spot.

## Home screen editing (iPhone and iPad in portrait)

The handheld home screen is arranged per device, like a phone's own home screen, and saved in `localStorage` (`lar.home`): which widgets it shows, their order, size, look and the details each shows (see `widgets.md`), plus the order of the app icons with the page breaks started by hand, the apps removed from the home screen and the Dock's apps. Apps the layout does not know yet go at the end; unknown or broken entries fall back to the default (storage and system side by side, network across).

- A long press on a widget offers Customize, Edit Home Screen and Remove; on an app icon, Open, Add to Dock (while it has room), Remove from Home Screen and Edit Home Screen; on the background, Add widget, Add link and Edit Home Screen. Edit Home Screen is also in the account menu.
- While editing, widgets and icons wiggle (still when animations are off), a finger drags any item (server card, widget, player, app or link) to any cell of any page: the cell it would land in is outlined, and it stays exactly where it is dropped, gaps included, with the other items keeping their cells (one it lands on takes the cell it left when it fits there, others move to the first free spot), a tap on a widget opens its settings and the round badge removes it. Holding an icon at the left or right screen edge turns the page after a short wait and keeps turning while the finger stays there; past the last page there is an empty spare page to drop on. Pages left empty disappear. The badge on an app removes it from the home screen (it stays installed); the Dock's icons wiggle too, reorder among themselves and their badge sends them back to the pages. While editing, an app icon dragged onto the Dock goes in where it is dropped (the Dock lights up under it, and the icon floats above the pages since they clip what leaves them), as long as the Dock has room; a Dock icon pulled up out of the Dock goes back to the end of the pages. Widgets, links and installed apps stay on the pages. The Dock holds up to 4 apps on a phone and 8 on wider screens, and may be empty. The top bar has Add and Done; Add lists the widget kinds and the removed apps, which come back at the end; Escape or a tap on empty space also ends editing.
- Customize changes size and details at once; the last detail cannot be hidden. Add widget lists every kind (kinds can repeat), up to 12 widgets.

## App icons and their state (desktop and home screen)

Every installed app shows as an icon on the desktop and on the phone and tablet home screen, and an app being installed shows up at once as a faint ghost in the cell it will keep (`shell/common/presence/useAppIcons.ts`, fed by `GET /api/v1/apps/presence` and its live `presence` events). While a job runs (install, update, settings, removal) a thin bar under the glyph shows its progress. A small badge in the corner says what is happening for every state except running: installing, updating, applying settings, removing, restarting, stopped (the icon also turns grey), partly running or error (`PresenceIcon`). A tap opens the app; a ghost opens the live install log. The long-press or right-click menu is the app's own menu (open, start/stop, restart, settings, logs, install log while a job runs, uninstall). On the home screen it adds Remove from Home Screen; removed apps come back from Add.

## Editing desktop widgets

Desktop widgets use the same model and editors as the home screen's: kind, size (small square or wide card) and the details each shows. Which widgets the desktop has is kept per device in `localStorage` (`lar.desktop.widgets`, `shell/desktop/widgets/widgetStore.ts`); where they sit stays in the shared desktop layout. Right-click or a long press on a widget offers Customize (size and details, or remove), Add widget and Remove widget; on the bare desktop it offers Add widget. A new widget starts next to the top of the widget column and takes the nearest free cell; a widget that grows pushes the ones it would cover to their nearest free cells.

## Editing the desktop Dock

The Dock keeps the catalogue's pinned apps until it is edited; from then on its list is kept per device (`lar.desktop.dock`, `shell/desktop/dock/dockStore.ts`), up to 16 apps. Right-click or a long press on a Dock icon offers Open or Show, Keep in Dock or Remove from Dock, and Quit for a running app; an app that is only running shows after the kept ones and can be kept from there. The launcher's icons offer Keep in Dock or Remove from Dock too, so a built-in app taken out of the Dock comes back from there. Kept apps drag to a new place among themselves; the launcher and Mission Control buttons stay first.

Ways to put an app in the Dock:
- **Drag it there.** A desktop icon of an installed app dropped on the Dock goes in at that place and also stays on the desktop; an app dragged out of the launcher (mouse or trackpad) makes the launcher step aside, follows the pointer and goes in where it is dropped. The Dock lights up while something is over it (`shell/desktop/dock/dockDrop.ts`). On touch the launcher's grid scrolls instead, and its long-press menu has Keep in Dock.
- **Its menu.** Desktop icons, launcher icons and running apps offer Keep in Dock (or Remove from Dock).
- **Add apps to the Dock.** Right-click or a long press on the Dock's free space opens a sheet with every app not in the Dock, built-in and installed alike; a tap adds one at the end, and the sheet stays open for more.

Installed apps kept in the Dock (ids `installed:<appId>`, as on the home screen) open their own page, show their state badge and progress like on the desktop, and are skipped while their app is gone or not loaded yet.

## Choosing the desktop's app icons

- Every installed app has an icon on the desktop by default; system apps (Store, Files, Terminal, Settings...) have none until the user puts them there.
- Any app icon's menu has **Remove from desktop**: the icon goes away and the app stays installed. Its saved position is dropped, so it comes back at the first free cell.
- To bring icons back, right-click or long-press the empty desktop and pick **Add apps to the desktop…**: a sheet lists every app without an icon (system and installed). A tap puts it on the desktop; the sheet stays open for more.
- The **All apps** menu of a system app also offers **Show on desktop** / **Remove from desktop**.
- System icons open their window; the menu also keeps or removes them from the Dock, like installed icons.
- The choice is kept on this device (`lar.desktop.icons`: installed apps taken off, system apps put on). Positions stay in the shared desktop layout, system icons under `app:sys.<id>`.

## Full screen when maximised (touch devices)
Settings › Appearance has a device-local switch (`lar.fullscreenMaximize`), shown only on touch screens. When it is on and the top window is maximised, the window covers the whole display: no margins, no rounded corners, the title bar grows by the top safe area, and the Dock and clock pill slide away. A small bar at the bottom edge brings the Dock back (tap or swipe up). An app picked from that Dock opens maximised too, so the user stays in full screen while switching apps; tapping the window hides the Dock again. Minimising or restoring the window returns to the normal desktop. Mission Control and the launcher keep working as usual.
