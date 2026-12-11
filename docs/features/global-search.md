# Global search (⌘K)

## Goal
One box that finds anything on the server and goes straight to it: an app, a Settings option, a file, an app in the Store, a link, or a quick action such as restarting an app. It works with the keyboard on a computer and with touch on a phone or tablet.

## Opening and closing
- ⌘K on a Mac, Ctrl+K elsewhere, toggles it on the desktop and on the handheld layout (a tablet with a keyboard). Escape, a click outside or the same keys close it.
- On the desktop, the search button in the server pill (top left) opens it, for touch screens and mice.
- On the home screen of a phone or tablet, the search button next to the account menu opens it, and so does a swipe down anywhere on the home screen (touch only, at least 64 px and mostly vertical). The swipe does nothing while the home screen is being arranged or while an app is open.
- Every opening starts with an empty box. On touch the box does not focus the field by itself, so the keyboard only appears once the field is tapped (as every dialog does).

## What it finds
Results on this device show first, ranked as the user types; results from the server follow in their own groups once typing pauses for a quarter of a second.

On this device:
- **System apps** (Files, Store, Monitor...), opening their window.
- **Installed apps**, with their own logo, opening their page the way the app is set to (window or tab).
- **Actions on each installed app**, named after it: "Restart Jellyfin", "Stop Jellyfin" or "Start Jellyfin" (whichever applies now), "Logs of Jellyfin" and "Settings of Jellyfin". Restart, start and stop run at once, like the same entries in the app's menu; logs and settings open the Apps window there. An app whose containers are gone has no restart.
- **Settings pages** and **the options inside them** ("Time zone", "SSH", "Wallpaper", "Two-factor authentication"...), each showing its page underneath ("Settings › General") and opening that page. Only pages the user may open appear, so members see their account options only. The option list lives in `web/src/shell/common/search/settingsIndex.ts` and reuses the labels the pages show.
- **Link shortcuts**, by title or address, opening in a new tab.
- **Quick actions**: Mission Control (desktop only), light, dark or automatic appearance, and sign out.

From the server, from two characters on:
- **In the Store**: up to 5 catalog apps not installed yet, with their tagline; each opens its Store page.
- **Files**: up to 5 files or folders whose names match, anywhere under the files root (the same search as the Files app, `GET /api/v1/files/search`), with the folder that holds them. A folder opens in Files; a file opens the folder that holds it.

Each group is asked only when the user may open its app. A failed or slow answer leaves its group empty; on-device results keep working while the server is busy or offline. A spinner shows while an answer is on its way, and "Nothing found" waits until it arrives.

## Ranking (on-device results)
- Case and accents are ignored. A title that starts with the query ranks first, then a word of the title, then the title containing it, then hidden keywords (a page's name for its options, an app's id, a link's host). A query of several words matches when each word starts some word of the title or keywords, so "restart jelly" finds "Restart Jellyfin".
- Ties keep the list order: system apps, installed apps (each app's page before its actions), links, Settings, actions. At most 8 on-device results show.

## Keyboard and screen readers
- The arrow keys move the highlight across every group, wrapping around; Enter runs it (not while an input method is composing); a click or tap runs a row.
- The field is a combobox and the results a listbox with one group per block, so screen readers follow the highlighted row and hear the group's name.

## How other apps are opened at a place
The search asks the Store to show an app and Files to show a folder through one-shot requests (`web/src/lib/requestChannel.ts`), then asks the shell to open the app. A request left before the app's window mounts is taken when it mounts, and only once, so reopening the app later starts where it normally does.

## Later
- A file index in SQLite FTS5 (plan L11), so file results come back instantly on large disks and can match words inside names.
- Selecting the found file in its folder, and searching inside text files.
