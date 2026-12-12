# Android server controls

The Android app starts a private LarOS server on this device when the owner
chooses Start server. The first start prepares its disk and may take several
minutes. Show preparation, boot, ready, stopping and failure separately. Only
offer the local panel after readiness. Open the fixed loopback address in the
user's browser. The launcher ignores incoming URLs and commands.

Keep the server in a foreground service with a partial wake lock while in use.
The ongoing notification returns to the controls and offers Stop. On Android 13
or later, ask for notification permission when the person starts the server.
If notifications are blocked, keep the controls available in the app. Show
the same state after rotation, a visit to the panel or closing the task.
Android may still end the process. Report an interrupted session on the next
visit and wait for the owner to start it again. Do not start at boot.

Only one machine runs at a time. Repeated start requests are harmless. A stop
request begins shutdown and leaves the foreground service active until the
machine exits. A failed start or unexpected exit must free the wake lock and
allow another attempt. Keep the service private and notification intents
explicit and immutable. Store no logs, passwords or panel addresses in
preferences. Exclude the private disk from Android backups.

Running the server uses battery. Stop it before making an external backup and
save that backup before uninstalling. Uninstalling removes the local disk.

## Checks

Exercise start, stop during preparation and boot, normal shutdown, and a
failed start. Try rotating, switching to the browser and swiping the task
away. Reopen from the notification, then repeat with notifications disabled.
Confirm the panel action is available only while ready, and test both locales
with large text and dark mode. After force stop, check that reopening offers
a manual restart.
