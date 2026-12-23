# Design system

LarOS uses light windows, translucent sidebars, inset content panels, colorful squircle icons and a glass Dock. All interface code, artwork and text must follow the clean-room rule.

## Where it lives
Everything is in `web/src/design/`, and apps import it only through `@/design` (`@` points to `web/src`).

```
design/
  tokens/      colours, icon tones, typography, spacing, shadows and materials, motion
  base/        reset, squircle, global utilities (index.css imports them all)
  theme/       theme and accent colour (appearance.ts) and the useAppearance hook
  components/  small parts: Button, IconButton, AppIcon, Card, ListGroup/ListRow, Toggle,
               Segmented, Select, TextField/SearchField, Badge, ProgressBar/Ring, Sparkline,
               BarChart, Spinner, Menu, Dialog, Sheet, EmptyState, Sidebar/SidebarItem
  layouts/     whole-screen parts: SplitView, Panel, PageHeader, Section
  hooks/       useMediaQuery
  lib/         cx (class name join)
  index.ts     the only entry point
```

## Rules
- **One component per folder**, with its `.tsx` and its `.module.css` (CSS Modules). No new global CSS outside `base/`.
- **Tokens only**: colour, spacing, radius, shadow and duration come from variables (`var(--space-4)`, `var(--label-2)`). A raw number is fine only for the component's own geometry.
- **Names by role**, not by hue: `--label`, `--label-2`, `--fill`, `--surface`, `--panel`, `--accent`.
- **Light and dark** through `light-dark()`: each token carries both values and the theme only switches `color-scheme` on `<html>` (`data-theme="light|dark"`; no attribute follows the system).
- **Reduce transparency** (`data-transparency="reduced"`) turns materials solid, like the system preference; **Dock magnification** off (`data-dock-magnification="off"`) keeps Dock icons still under the pointer. Both, with theme and accent, are stored by the settings API and cached in localStorage for the first paint.
- **Accent colour** in `data-accent` on `<html>`: blue (default), purple, pink, red, orange, yellow, green, graphite. Filled controls (primary buttons, highlighted rows and menu items) use `--accent-fill` and `--accent-fill-hover` with `--label-on-accent`: one value per accent for both themes, chosen so the text keeps at least 4.5:1 contrast (yellow takes dark text). `--accent` itself stays for indicators, links and rings.
- **Squircle**. Use the shared `sq` class with a visual `--sq-r: var(--radius-md)` or, for CSS modules, `border-radius: var(--corner-md)` together with `corner-shape: squircle`. Both use the same scale. Use `inherit` for both properties on nested overlays. Use `--radius-circle` only for true circles, such as avatars and status dots. Narrow tracks, indicators and badges have continuous corners. In browsers without native continuous corners, `sq-clip` adds a nine-slice mask to icons and tiles where supported. Other surfaces keep a rounded fallback to avoid clipping shadows, focus indicators and menus.
- **Control radii**. The [CSS Borders specification](https://drafts.csswg.org/css-borders-4/#corner-shaping) defines `squircle` as `superellipse(2)`. The shape determines curvature while the two radii set how far it reaches. Action corners use a horizontal radius of 68% of their nominal height and a vertical radius of 50% on supporting browsers. A segment inset subtracts the track padding from the outer radius. Text fields and pickers share the large field radius. These dimensions are LarOS design choices.
- **Actions**. Use `Button` for actions and `LinkButton` for navigation with button styling. The latter keeps normal anchor behaviour including keyboard access and opening links in a new tab. Use a `Button` ref to return focus from a dialog opened by the button.
- **Materials**: `.material` and `.material-thick` for glass (Dock, widgets, menus, dialogs). With "reduce transparency" on, they turn solid. The glass is painted by a `::before` layer behind the content (Safari loses the rounded clip of a `backdrop-filter` once a child gets its own layer), so a component using a material must not use `::before` itself.
- **Scrollbars** (`base/scrollbars.css`): thin rounded thumb on a transparent track that stops short of the corners, so a scrolling rounded panel never shows a square tip at its bottom-right corner (Safari with "always show scrollbars").
- **Full-bleed layers**: backgrounds, scrims and blurs (wallpaper, Mission Control, launcher, dialog overlays) cover the whole screen; only their content is inset by the safe areas.
- **Centered screens**: `.centered-screen` centers sign-in, setup, startup retry and public share cards within the four safe-area insets and a density-aware gutter. The screen can scroll when a card is taller than the available space.
- **Motion**: enter and leave animations use the duration and easing tokens; `.enter` and `.enter-stagger` for pages and lists; a device-local Animations toggle and the system reduce-motion setting stop them all. See [motion.md](motion.md).
- **Touch**: under `pointer: coarse` controls grow (`--control-*`) and text moves to the iOS sizes. Buttons, icon buttons and segmented options keep a 44 px minimum in both dimensions (`--tap`), including at the smallest density.
- **Fields with fixed text**: use the TextField suffix slot when a unit or domain completes the value. The fixed text is visible beside the input and linked to its accessible description. The input and suffix share a single outline for the resting, error and focus states.
- **Accessibility**: every icon-only button is an `IconButton` with a `label`; menus and dialogs come from Radix, which handles keyboard and focus. On touch screens, dialogs focus themselves and fields ignore `autoFocus`, so the virtual keyboard only comes up when the user taps a field. A dialog opened from a separate menu can return focus to that menu button.
- **Small files**: the linter (oxlint) warns above 200 lines per file and 90 per function, and `--deny-warnings` turns warnings into errors.

## Density
- Settings > Appearance > Density, listed largest to smallest: **Large**, **Default**, **Compact**, **Small** and **Smallest**, device-local (`lar.density`, `data-density` on `<html>`), like the font.
- It sets `--density` (Large 1.125, Default 1, Compact 0.875, Small 0.78, Smallest 0.7), which multiplies every `--space-*` and `--control-*` token, the window title bar height and the Dock (with the room the desktop keeps for it), and `--density-text` (1.08, 1, 0.94, 0.9, 0.86), which scales the type more gently. Touch targets keep `--tap` (44 px) at every density. Handheld app icons follow it too.
- Components get this for free by using the tokens; a new fixed size in px that should follow the density is written `calc(<px> * var(--density))`.
- Device-local choices share one helper, `design/lib/deviceChoice.ts` (fonts, density, icon size and icon pack).

## Icon size
- Settings > Appearance > Icon size holds two choices, each listed largest to smallest: **Extra large**, **Large**, **Medium** (default), **Small** and **Extra small**, both device-local. Separate from Density: only app icons and what holds them change.
- **Desktop and home screen** (`lar.iconSize`, `data-icon-size`, `--icon-scale`): the desktop icon tiles, their grid cells and the add-link tile, and the handheld home screen icons.
- **Dock** (`lar.dockIconSize`, `data-dock-icon-size`, `--dock-icon-scale`): the desktop Dock's zoom and the room the desktop keeps for it, and the handheld Dock's icons.
- Both scales are 1.3, 1.15, 1, 0.88, 0.76 (the same numbers as `ICON_SCALE` in `design/theme/iconSize.ts`) and multiply on top of `--density`.
- Desktop icon positions are stored in unscaled pixels (`icons/grid.ts` `cellToPoint`); the screen position is `cellToScreen(cell, scale)` and a drop point goes back with `screenToPoint`, so every device keeps the same arrangement whatever its icon size. Bigger icons fit fewer cells; an icon past a full grid is left out, as on a small screen.
- On the handheld home screen the cell size the grid aims for grows with the scale (`pages.ts` `gridFor(..., scale)`): fewer rows and, on a tablet, fewer columns; a phone keeps four columns.

## Glass
- Glass surfaces (`.material`, `.material-thick`, window frames, the Dock, menus, widgets) blur and tint what is behind them and carry a soft highlight across the top (`--material-sheen`), like light catching a pane.
- Dialogs, sheets and the command palette sit over a dimmed and slightly blurred backdrop (`--scrim` + `--blur-scrim`), so the page behind reads as out of focus, not just darker.
- Reduce transparency (system setting or Settings > Appearance) turns every blur and sheen off and uses solid panels instead.

## Icons
- One catalog, `web/src/design/icons/catalog.ts`, imported as `@/design/icons`. Screens never import an icon package directly; a new icon is one line in the catalog.
- The glyphs are Hugeicons' free stroke-rounded set (`@hugeicons/core-free-icons`, MIT). The paid styles (solid, duotone, bulk...) are not used. Stroke width 1.75 by default.
- Catalog names are what the screen needs (`Folder`, `Trash2`, `Settings`), not the package's names, so changing the glyph behind a name touches one line.
- Glyphs are decorative (`aria-hidden`) unless given an `aria-label`; the control around them carries the name.
- **Motion**: an icon can declare a hover motion (`spin`, `down`, `up`, `forward`, `back`, `wiggle`, `pop`, `pulse`). It plays when the control that holds it (button, link, menu item, option, tab, or any `data-icon-host` element) is hovered or focused, once and briefly, and never with reduced motion. Pick a motion only when it says something: settings turn, downloads drop, trash wiggles, add pops. CSS in `base/icon-motion.css`.
- App icons stay `AppIcon`: a squircle with the app's gradient and a white glyph from the catalog.

## Icon packs
- Settings > Appearance > Icon style swaps the drawing behind every catalog name, on this device only (`lar.iconPack`, `data-icon-pack`, `design/theme/iconPack.ts`): **Hugeicons** (default, in the main bundle), **Lucide**, **Phosphor**, **Tabler**, **Fluent** (Microsoft), **Material** (Google Material Symbols, rounded) and **MingCute**. Only permissive licences (ISC, MIT, Apache-2.0); Solar (CC BY 4.0) and Iconoir (too many missing icons) were left out. Credits in `CREDITS.md`.
- Each pack is `design/icons/packs/<id>.json` (`{ size, stroke, icons: { Name: svgBody } }`), a lazy chunk of 35 to 110 KB loaded only when chosen. The first paint waits for it (`initIconPack` in `main.tsx`), so icons don't swap after loading. `glyph(name, hugeicon, motion)` draws the pack's body when there is one and falls back to Hugeicons otherwise. Line packs take the glyph's `strokeWidth` (scaled to their grid); filled packs ignore it.
- The JSON is generated, never edited: `npm run icons:packs` (`web/scripts/icon-packs/`) reads the catalog names, finds each in every set through `concepts.mjs` (candidate names) and `packs.mjs` (set, suffixes, per-pack overrides) from the `@iconify-json/*` dev dependencies, and fails when a set has no match. It also writes `samples.json`, the four icons each Settings card shows. A test checks that every pack covers every catalog name, so **a new catalog icon needs a regenerate** (and a concept line when the name differs from the sets' own).

## Fonts
- Three choices in Settings > Appearance: **Nunito** (default), **Inter** and the **system** font. The choice is device-local (`localStorage` key `lar.font`) and applied as `data-font` on `<html>`; Nunito sets nothing.
- Nunito and Inter ship inside the build as variable fonts from `@fontsource-variable/*` (SIL OFL 1.1, see `CREDITS.md`). No font is ever loaded from a CDN.
- Components use only `var(--font)` and `var(--font-display)`, never a family name. Code in `design/theme/fonts.ts`, tokens in `design/tokens/typography.css`.

## Component notes

- `ChoiceField` keeps mutually exclusive choices in a keyboard-accessible row when the form pane has room. Narrow windows use the native picker with the same label and selection. Keep navigation such as Monitor tabs visible, and use `Select` directly for long lists.
- Window and sheet title bars share `--header-height` (44 px by default, bounded to 40–48 px with a mouse, 52 px on touch). This excludes safe insets. Center the title and actions on the same line. Wrap longer sheet descriptions within a bounded scroll area so the form remains reachable. Separate the scrollable body from the bar and keep resize handles clear of the actions.
- `Sheet` keeps long forms and actions reachable on phones. Use `Dialog` for confirmations and short tasks. Touch inputs, switches, sheet navigation and selectors reserve at least 44 CSS pixels in height.
- `Toggle` keeps a round thumb inset by 2 px on either end of a 40 × 24 px track (51 × 31 px on touch). The track follows the thumb with a softer continuous curve (`superellipse(1.2)`) and falls back to semicircular ends. Pressing stretches the thumb inward. Travel stays inside the track, including when reversed. Keep the focus ring around the visible track and the whole touch target interactive.
- `Dialog`: an opaque sheet (never glass, so busy content behind it cannot make it hard to read) over a dimmed backdrop.
- `Sheet`: the large sibling of `Dialog`, for forms that need room. Fixed header with a close button, a body that scrolls (a size container, so forms inside lay out by the width they really get), an optional section list (`nav`: a column on the left, a sideways strip on phones) and a footer bar that `SheetFooter` fills from inside the body, so the actions stay in reach. `SheetPage` keeps a section mounted but hidden, and only the visible page's footer shows. Sizes: `md` (720 px) and `lg` (960 px wide, 85% of the height); nearly full width below 900 px, full screen inside the safe areas below 640 px, where it rises from the bottom.
- `Sheet` section list: each section's glyph is drawn in the accent colour and turns white on the selected row; apps pass bare glyphs.
- `AppIcon`: with `src` it shows the logo on a white tile; if the image fails to load it falls back to the glyph and tone, and tries again when `src` changes. `size` takes px or any CSS length (`clamp(...)` for a size that follows the screen); the corner radius follows it. `shadow` lifts the tile with a soft drop shadow, drawn on a wrapper because the Safari squircle mask would cut it.
- `Tooltip`: a small dark bubble after 500 ms of hover or on keyboard focus, never on touch. `IconButton` always shows its label in one (no native `title`), except while disabled. Other controls wrap themselves in `<Tooltip content=...>` only when their visible label is shorter than what they do.
- `Skeleton`: grey placeholder with a slow sheen (stopped when motion is off) shaped like what loads: `line` (default), `circle` or `block` (squircle, radius from `--sq-r`). The loading region carries `role="status"` and the label; skeletons themselves are hidden from screen readers. Prefer it to a spinner when the shape of the result is known.
- `PageHeader`: with no eyebrow, title or subtitle it renders no heading and shrinks to a slim toolbar row (leading control and actions only), for detail pages that bring their own banner.
- `ContextMenuArea`: right-click, Shift+F10 or a finger (or pen) held still for 500 ms opens the menu at the press point. The hold tolerates 10 px of jitter, works on elements that are also draggable (the hold ends the drag before it moves anything) and on iOS, which never sends `contextmenu` itself; the click that follows the lift is dropped, so the element does not open too. Moving farther starts the drag instead.
- Menu placement and motion: a mouse menu opens at the pointer, to its right (flipping left at the edge). A finger-held menu goes above or below what was pressed, centred on it, on the side with more room, and the pressed element lifts slightly while it is open; on something as tall as half the screen (the home screen background) it hangs from the finger towards the middle of the screen (`design/lib/menuPlacement.ts`). Menus fade in and grow from the point they open from (the scale sits on an inner box so Radix measures the real size), items arrive a few milliseconds apart, a pressed row sinks a little, and closing fades and shrinks. Android gives a short buzz on a long press.
- `TextArea`: the multi-line sibling of `TextField`, same label and error wiring, resizable vertically; `code` makes it monospaced.

## Macro components
- `SplitView`: sidebar on the window's glass and a rounded content panel. Below 640 px of **window** width (container query) the sidebar floats over the panel and the app decides when to show it.
  - Collapsing: every app with a sidebar keeps the choice with `useSidebarOpen(appId)`. The choice is device-local, stored in `lar.sidebar` as the list of collapsed ids, and shared by every window of the app.
  - It passes `sidebarToggle` (`label`, `showLabel`, `onToggle`). In a window the toggle sits in the title bar, just before the window controls, in the same spot open or collapsed (`TitleSlotContext` / `useTitleSlot`, provided by the shell's window). Without a title bar (full screen on iPhone and iPad) a "Hide Sidebar" button sits at the top of the sidebar, and the app shows its own "Show Sidebar" button in its header only while the sidebar is collapsed and `useTitleSlot()` is null.
- `Panel`: the inset rounded content area of apps without a sidebar.
- `PageHeader`: eyebrow, large title, subtitle and actions on the right. In a narrow window the title wraps and the actions stay beside it while they fit, moving to their own row only when they do not.
- `Section`: a block with an optional title whose children stack or flow in a responsive card grid. `inset={false}` drops its padding, for a section inside a box that already has some.
- `ListGroup` + `ListRow`: a card of rows separated by hairlines, as in Settings. At row widths up to 520 px, subtitles wrap so long descriptions or folder paths remain readable, even when a sidebar narrows the content area. Trailing controls and chevrons stay together when a row wraps.
- `ListRow` with `multiline` wraps the title and aligns the leading and trailing controls with the top of the text. Use `details` for related lines below that run to the same trailing edge. Use `stackTrailing` when a text action needs a separate, right-aligned line below 480 px of row width.

## Tooling
- TypeScript 7 (native `tsc`) for type checking.
- oxlint (Rust) instead of ESLint: typescript-eslint still requires TypeScript below 6.1, and oxlint does not depend on the `typescript` package. Rules in `web/.oxlintrc.json` (React, hooks, TypeScript, accessibility, no import cycles, no `export default`).
- `npm run check` = types + lint + tests.
- **Charts**: `Sparkline` draws smooth (non-overshooting) curves over a soft gradient fill, faint dashed guides and a pulsing dot on the newest reading; lines glide to new values where the browser animates `d` (Chromium). `Ring` has a gradient arc with a soft glow and sweeps in from empty; `ProgressBar` fills with a gradient and grows in. The pulse stops with reduced motion or Animations off.
- **Micro-interactions are built into the primitives.** Every pressable primitive has hover (pointer devices only), press and keyboard focus states with the motion tokens: Button and IconButton spring down when pressed and the primary button is lightly raised (top highlight, accent shadow); a clickable ListRow lights up as a soft pill and its chevron nudges; Sidebar items press down and the selected page's icon hops; Toggle's thumb stretches while held; Segmented options press; interactive Cards lift on hover; a success Badge's dot breathes. Screens get all of this by using the primitives instead of styling raw buttons.

## Design checks

Run `npm --prefix web run lint:design` to check production CSS and TypeScript. Use a
semantic palette entry for a new role and compose translucent layers with `color-mix`.
Keep static variable names resolvable. A component's private variable stays local unless
its parent explicitly provides it. Radix contributes its own layout properties. Import
application fields from the public entry point. The check covers static declarations and
references. Use browser tests for runtime styles, conditional rendering, the computed shape
and focus behavior.
