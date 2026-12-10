# Desktop icons of installed apps

## Goal
Every installed app has an icon on the computer desktop, like files on a Mac desktop. The icons appear and go away as apps are installed and removed. They can be arranged freely, and they give quick access to everything about the app.

## Behaviour
- **Appear right away.** The desktop follows the app events stream (`/api/v1/apps/events`). When a job ends or a container changes, it reloads `GET /api/v1/apps`, so a newly installed app shows its icon without a page reload. Icons animate in.
- **Grid.** Icons sit in cells of 96 × 104 px that start under the server pill, the same cells as the link shortcuts. The links and their "Add link" tile take the first cells, column by column. A new app takes the first free cell after them. On wide screens the default widget column on the right is kept free. Icons and widgets share one saved layout: each part replaces only its own ids (`app:*`, `widget:*`), so moving one never resets the other.
- **Drag.** Pressing and moving more than 4 px drags the icon (mouse or finger). On release it goes to the free cell nearest the drop point and never lands on another icon or a link. A short press without moving opens the app.
- **Open.** A click or tap opens the app's web page in a new tab (same host name, the app's port and path). Apps without a web page do nothing on click.
- **Actions.** Right-click or a long press opens the menu: Open, App settings, Edit Compose, Change port, Environment variables, Logs, Start or Stop, Restart, Remove. The settings items open the Apps window at that app and section (`openAppSettings`). Remove asks first, with the option to delete the app's data.
- **Stopped apps** show a grey, faded icon.

## Saving positions
- `GET /api/v1/desktop/layout` returns `{ items: [{ id, x, y }] }`; `PUT` replaces the whole list and returns it. Both need a session.
- Ids name what the icon stands for, such as `app:jellyfin`: 1 to 96 ASCII letters, digits or `-_:.`. At most 500 items, each id once, x and y from 0 to 20 000 CSS px. Anything else is `400 invalid`.
- Positions are in pixels, so they survive a change of screen size. On load each saved spot is fitted into the current grid; when two icons would share a cell, the later one moves to the nearest free cell.
- The server keeps one layout for the whole server (the desktop is shared by everyone who signs in).
- The interface sends only the icons it shows, so positions of removed apps disappear on the next drop.
- A failed save keeps the new spot for the session; the next drop tries again.

## Edge cases
- A grid too small for every icon leaves out the ones that do not fit, until the window grows.
- Apps that are being installed show up once their install job ends.
