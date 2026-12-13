# Widgets

## Goal

Glanceable blocks on the desktop and on the phone/tablet home screen. People pick which ones they
want, how big they are, how they look and what each shows, so the screen fits their server and
their taste.

## Kinds

| Kind | Shows | Details to pick | Own settings |
|---|---|---|---|
| Storage | How full the data disk is and the free space | none | none |
| System | CPU, memory and temperature rings | CPU, memory, temperature | none |
| Network | Download and upload speed, with a live chart | download, upload, chart (not in a small widget) | none |
| Uptime | How long the server has been on, and since when | none | none |
| Clock | The local time (digital or a clock face) and the date; in a wide or large widget, up to three other cities with their offset from local time | date, seconds (off by default), other cities | face, other cities |
| Note | A short text kept on this device (up to 1000 characters) | none | the text |
| App | One installed app: its state, CPU and memory; with room, download/upload speed (from two readings 5 s apart) and, large, a CPU chart | CPU, memory, network | which app |
| Apps | How many apps run, are stopped, busy or in trouble; with room, the apps with their state, problems first | none | none |
| Disks | The worst SMART health of the physical disks, how many there are and the hottest temperature; with room, each disk | none | none |
| Updates | Whether a newer LarOS is out (download progress while it runs) and the version running | none | none |
| Remote access | Tailscale's state and the server's tailnet name; with room, the devices, online first, and how many are online | none | none |
| Power | What the server draws now, measured or estimated; with room, a chart of the last five minutes | none | none |
| Shortcuts | Link icons (4 small, 8 wide, 16 large) that use each shortcut’s opening preference | none | which links (all until one is turned off) |
| Now playing | The song playing from Files with play/pause; with room, skip buttons and the time | none | none |
| Docker space | Everything Docker holds on disk and what a cleanup could free; with room, each category | none | none |
| Weather | The temperature and sky now at a chosen city with today's high and low; wide, the next hours; large, also the next six days with the chance of rain ([weather.md](weather.md)) | next hours, next days, feels like/humidity/wind (off by default) | the city |

Kinds can repeat: two clocks with different cities, or one app widget per app, are fine.

Server widgets ask the server again while they are on screen and skip rounds while the page is
hidden: app usage and power every 5 s, disks and remote access every minute, updates and Docker
space every 10 minutes, weather every 15 minutes. They reuse the existing routes (`/apps/{id}/stats`, `/disks`, `/updates`,
`/tailscale/status`, `/power/now`); an app widget whose app was removed asks to pick another.

## Sizes

- **Small**: a square (168 px on the desktop; 2 x 2 cells on the home screen).
- **Wide**: two squares side by side (352 x 168 px; the whole row, 2 high).
- **Large**: four squares (352 x 352 px; 4 x 4 cells, clamped to the screen).

On the phone home screen, widgets keep their grid spans and saved positions.
Shorter rows, smaller gaps and tighter card padding leave more room for
icons. Storage and network charts use less height while keeping their
values visible. The tablet and desktop use their regular layout.

## Looks

- **Glass** (default): blurred wallpaper behind, a coloured icon tile and a faint glow of the colour.
- **Tinted**: filled with the colour, text and charts in white (near-black on yellow, where white does not read).
- **Clear**: no background; text in the wallpaper's text colour with a soft shadow.

The colour is one of ten tones; until the user picks one the widget keeps its kind's own.

## Rules

- Everything is edited from the widget's **Customize** sheet (right-click or long press): size,
  style, colour, details, the kind's own settings, and removal. Changes apply at once.
- The last detail of a widget cannot be turned off, or it would be empty.
- Settings are per device (`lar.desktop.widgets` and `lar.home` in `localStorage`); where widgets
  sit on the desktop is shared (see `desktop.md`).
- Stored widgets are cleaned when read: unknown styles, tones and time zones are dropped,
  settings of another kind are ignored, at most three cities and 1000 note characters are kept.
- Other cities are listed only in wide and large clocks; a small clock has no room for them.
- Links and buttons inside a desktop widget keep their click: pressing them never starts a drag
  (drag the widget by its header or empty space).

Code: model in `web/src/shell/handheld/home/widgetModel.ts`, frame and kinds in
`web/src/shell/desktop/widgets/`, editors in `web/src/shell/handheld/home/WidgetSettings.tsx`.
