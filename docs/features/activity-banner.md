# Activity banner

Administrators can leave the Store while an app installs. A short banner reports the task,
the app and any measured progress. Select the task to see the live log. Swipe up, press the
close button or let the banner fade to continue working. Hiding a banner leaves the task and
its notification history alone. The bell lists all running app jobs above its recent alerts.

## Behaviour

- The desktop, tablet and phone share one banner at a time. It stays clear of the Dock,
  accounts for screen insets and sits behind menus and modal dialogs. It never opens a
  window on its own. Keyboard users can press F8 to focus the banner. Hover and focus pause
  the timer. Reduced motion and the LarOS animation setting apply.
- The shared app event feed supplies install, update, rollback, removal and configuration
  progress. The first snapshot can contain old results. Only a job seen running can announce
  its result. A dismissed progress banner stays hidden through progress changes. Completion
  or failure can still appear. The log remains available from the banner even for a failed
  install with no app icon.
- The notification center refreshes after a result. The server keeps the history, including
  app events. Its app entries do not trigger a second banner. Other new unread alerts, such
  as disk, power and backup events, can show a banner on the next visible poll. The first
  page establishes a baseline. Opening, clearing or reloading the center does not replay it.
- Closing the software update sheet while LarOS is updating allows the banner to track that
  attempt in the background. Selecting the activity reopens the sheet.
- When the platform supports app badges, the installed LarOS icon mirrors the center's
  unread count. Reading the last alert or leaving the admin session clears the badge.
  Browser restrictions on badging leave the bell unaffected.
- Activity belongs to the signed-in administrator's shell. Sign-out or a change of account
  discards it. No activity is stored in browser storage. This feature uses in-app notices
  only and requests no browser permissions.
