# Motion

## Goal
Every part of the interface moves in the same calm way: windows open and close, menus and dialogs fade in and out, pages and lists slide in. Motion helps people see where things come from and go to. It never slows them down, and anyone can turn it off.

## Tokens
Durations and easings live in `web/src/design/tokens` (`--duration-*`, `--ease-*`). Components use the tokens, never raw numbers, so one switch can stop everything.

## Rules
- **Enter and leave.** Things that appear also animate when they go away. Dialogs, menus and popovers play their enter animation in reverse on `data-state="closed"`. Windows play a close animation, and minimising shrinks the window towards the Dock. The window manager keeps a leaving window mounted until its animation ends, with a 600 ms fallback so a missed `animationend` never leaves a ghost window. A leaving window ignores the pointer.
- **Pages and lists.** `.enter` slides content in when a page or folder changes (keyed by page or path). `.enter-stagger` with `--i` delays list items by 24 ms each, capped at 8 steps so long lists stay quick.
- **Sidebars.** Hiding a `SplitView` sidebar slides it out and the panel follows; showing it slides it back. The sidebar stays laid out while hidden (invisible, out of the tab order), so nothing plays when a window first opens.
- **Drill-in.** Opening an item (an installed app, a store app) slides its page in from the right; going back brings the list in from the left.
- **Press.** Buttons, tiles and chips shrink slightly while pressed; a touch hold that opens a context menu shrinks the item over the hold and springs back when the menu opens.
- **Handheld.** Full-screen apps rise in and sink back out on close.
- **Short.** Nothing takes longer than about 300 ms, except the minimise animation.

## Turning it off
- Settings > Appearance > Motion > Animations. The choice is stored per device (`localStorage` key `lar.motion`), because a slow tablet and a fast desktop may want different answers.
- When off, `html[data-motion="off"]` sets the duration tokens to zero and cuts every animation and transition to almost nothing.
- The system "reduce motion" setting always wins: the same rules apply under `prefers-reduced-motion: reduce`, even with the toggle on.
- Progress indicators (`role="status"`) keep spinning in both cases, because they carry meaning.

## Edge cases
- A window closed while its open animation is still running goes straight to the close animation.
- With animations off, `animationend` still fires after the near-zero animation, so closing works the same way.
