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

Kinds can repeat: two clocks with different cities are fine.

## Sizes

- **Small**: a square (168 px on the desktop; 2 x 2 cells on the home screen).
- **Wide**: two squares side by side (352 x 168 px; the whole row, 2 high).
- **Large**: four squares (352 x 352 px; 4 x 4 cells, clamped to the screen).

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

Code: model in `web/src/shell/handheld/home/widgetModel.ts`, frame and kinds in
`web/src/shell/desktop/widgets/`, editors in `web/src/shell/handheld/home/WidgetSettings.tsx`.
