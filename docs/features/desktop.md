# macOS-style desktop

Lar's own description. The experience reference is macOS (Sonoma/Sequoia onwards); no code, CSS, icons or text from other projects.

## Goal
Anyone who opens Lar on a computer should feel they are on a Mac: menu bar at the top, Dock at the bottom, windows with the three coloured buttons, translucent materials and continuous corners. On iPhone and iPad, the same identity becomes a home screen with an icon grid and full-screen apps.

## Visual language
- **Continuous corners (squircle)**: every rounded element uses a continuous curve, not a circular arc. In Chromium, `corner-shape: squircle` with a radius about 1.6× the usual radius. In Safari/WebKit, a 9-slice SVG mask with the same curve; elements with a large shadow carry the shadow on a wrapper (`filter: drop-shadow`) so the mask does not clip it. A single CSS utility (`.sq`, with the `--sq-r` variable) applies this.
- **Materials**: menu bar, Dock, menus, sidebars and panels use glass (`backdrop-filter: blur() saturate()`) with a light or dark tint and a thin 1 px inner border. No glass when the user asks for reduced transparency.
- **Typography**: system stack (`-apple-system`, `BlinkMacSystemFont`, `"SF Pro"`, Inter, sans-serif), 13 px as the base control size, window titles at 13 px semibold.
- **Colours**: light and dark theme through variables, with an accent colour chosen by the user (blue by default; also purple, pink, red, orange, yellow, green, graphite). Selections, focus and primary buttons use the accent.
- **Motion**: short springs (spring `linear()`) for opening, minimising and snapping; respects `prefers-reduced-motion`.
- **Icons**: app icons in a squircle with each app's own gradient; interface icons from `lucide-react`.

## Menu bar
- 28 px strip at the top, glass.
- On the left: Lar logo (opens a menu with "About This Server", "Settings…", "Restart…", "Shut Down…", "Log Out"), the focused app's name in bold and that app's menus (each app declares its own: File, Edit, View, Window, Help).
- On the right: status icons (network, optional CPU usage), Control Centre, date and time in the local format.

## Dock
- Centred at the bottom, glass, continuous corners. 48 px icons with smooth magnification on hover (can be turned off in Settings).
- A dot under the icon of open apps. Clicking opens the app or brings it to the front; on an app already in focus, it minimises.
- Separator before the Trash and the minimised windows.
- Context menu on the icon: Open, Keep in Dock, Quit.

## Windows
- Title bar integrated with the content ("unified toolbar" style): traffic lights on the left (close red, minimise yellow, zoom green), symbols only appear when hovering over the group; unfocused windows have grey traffic lights.
- Continuous 12 px corners, larger shadow on the focused window.
- Resize from the four edges and four corners, with a minimum size per app.
- Double-clicking the title bar maximises or restores.
- Minimise animates into the Dock; close removes; focus brings to the front.
- Each app's position and size are saved in the browser.

## Snapping while dragging
When dragging a window by its title bar:
- Pointer touching the **top** edge: fills the usable area (between menu bar and Dock).
- **Left** or **right** edge: half of the screen on that side.
- Screen **corners**: a quarter in that corner.
- A translucent preview with continuous corners shows the area before releasing; releasing applies it with a spring animation.
- Dragging a snapped window unsnaps it, returning it to its previous size, keeping the pointer at the same proportion along the title bar.
- Holding Option (Alt) while dragging disables snapping.
- Shortcuts: Ctrl+Option+← / → / ↑ / ↓ snap left, snap right, maximise and restore.
- 8 px margin between snapped windows and the edges.

## Mission Control
Ctrl+↑ or a three-finger trackpad gesture (when available) shows all windows side by side; clicking picks one.

## iPhone and iPad
- Width under 900 px or a touch pointer: home screen with wallpaper, icon grid (4 columns on iPhone, 6 on iPad), glass Dock with 4 apps.
- Apps open full screen with a large iOS-style navigation bar and a back button; swiping from the left edge goes back.
- Respects safe areas, the virtual keyboard and rotation; no pinch zoom.

## Apps
- **Finder (Files)**: sidebar with Favourites (Home, Documents, Downloads, Media, Trash) and locations; toolbar with back/forward, path, icon/list/column views, search. List with sortable columns (name, date, size, kind). Double-click opens a folder; drag to move; upload by dragging from the computer; context menu (open, download, rename, move to trash, new folder). Uses the `files` API.
- **Terminal**: xterm.js connected to the `terminal` WebSocket, the system monospaced font, tabs.
- **Monitor**: the current Activity Monitor, in the new look.
- **Settings**, **Store** and **Apps** arrive in phase B (see `docs/plan.md`).

## Edge cases
- A window is never completely off screen: when the browser is resized, it is brought back.
- Snapping uses the real usable area (excluding menu bar and Dock).
- Automatic theme follows `prefers-color-scheme`.
