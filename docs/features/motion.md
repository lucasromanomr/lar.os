# Motion

## Goal
Every part of the interface moves in the same calm way: windows open and close, menus and dialogs fade in and out, pages and lists slide in. Motion helps people see where things come from and go to. It never slows them down, and anyone can turn it off.

## Tokens
Durations and easings live in `web/src/design/tokens` (`--duration-*`, `--ease-*`). Components use the tokens, never raw numbers, so one switch can stop everything.

## Rules
- **Enter and leave.** Things that appear also animate when they go away. Dialogs, menus and popovers play their enter animation in reverse on `data-state="closed"`. Windows play a close animation, and minimising shrinks the window towards its current Dock icon. Restoring brings it back from that icon. The window manager keeps a leaving window mounted until its animation ends, with a 600 ms fallback so a missed completion event never leaves a ghost window. A leaving window ignores both the pointer and the keyboard. Focus passes to the next window. After the last one exits, focus returns to its Dock icon or to the Launcher if that icon disappears.
- **Pages and lists.** `.enter` slides content in when a page or folder changes (keyed by page or path). `.enter-stagger` with `--i` delays list items by 24 ms each, capped at 8 steps so long lists stay quick.
- **Sidebars.** Hiding a `SplitView` sidebar slides it out and the panel follows; showing it slides it back. The sidebar stays laid out while hidden (invisible, out of the tab order), so nothing plays when a window first opens.
- **Drill-in.** Opening an item (an installed app, a store app) slides its page in from the right; going back brings the list in from the left.
- **Press.** Buttons, tiles and chips shrink slightly while pressed; a touch hold that opens a context menu shrinks the item over the hold and springs back when the menu opens.
- **Desktop.** A window grows into place and contracts on close. The Dock marker grows when an app starts and widens when its window comes forward. Only a hovering pointer lifts app icons.
- **Tablet.** With a coarse pointer, windows also rise from below and dip when dismissed. Dock and Launcher controls compress under a finger and release without leaving a hover state behind.
- **Phone.** The home screen recedes as a full-screen app rises. Closing returns the app downwards, while a swipe from the left edge dismisses it to the right. Home icons work again as soon as dismissal starts.
- **Short.** Nothing takes longer than about 300 ms, except the minimise animation.

## Window performance

- Maximising, snapping and restoring first capture the visible rectangle. Lay out the destination once and animate the difference with a transform. Keep the workspace bounds stable when a touch window fills the screen. The top bar and Dock return when it leaves full screen.
- Coalesce pointer movement to one preview per display frame. Move by translation, resize only the affected dimensions and commit geometry on release. Update the snap overlay only when its target changes. Capture loss uses the last valid coordinates.
- The Dock mark contracts on minimisation. The address bar fades and slides while the embedded page changes size once. The Store confirms a save with a short checkmark animation.

## Turning it off
- Settings > Appearance > Motion > Animations. The choice is stored per device (`localStorage` key `lar.motion`), because a slow tablet and a fast desktop may want different answers.
- When off, `html[data-motion="off"]` sets the duration tokens to zero and cuts every animation and transition to almost nothing.
- The system "reduce motion" setting always wins: the same rules apply under `prefers-reduced-motion: reduce`, even with the toggle on.
- Progress indicators (`role="status"`) keep spinning in both cases, because they carry meaning.

## Edge cases
- Opening and closing use distinct keyframes. An app closed during or after its entry plays an actual exit and finishes on its own animation end.
- Reopening a closing or minimising app cancels the pending action and its timer. A previous exit cannot dismiss the next app or shorten a later exit.
- With animations off, window placement and minimisation finish immediately. Closing still receives a near-zero animation end event.
