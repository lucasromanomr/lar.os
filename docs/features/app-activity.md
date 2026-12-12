# Live app activity

The signed-in session owns one installed-app overview and one stream of jobs
and container events. Store, Apps, search, Settings and the desktop or home
screen must agree when an app is added, renamed, stopped or removed. Reuse
the same data across open windows. Refresh once a job ends, when a direct
change succeeds or after reconnecting. A late request must not replace newer
data or carry the previous account's jobs into the next session.

The installation plan offers Install and Install in background. Both use
the same port choices, environment and explicit permission checks. Install
opens the log. The background option leaves the Store available immediately.
While a job runs, Run in background closes its log without cancelling the
server job. Reopen it from the app in the Store or Apps.

A returned job ticket makes work visible immediately. While an app installs,
show a temporary icon that can open the job log even before the installed
app exists. Keep the catalog action busy until installation has settled.
An update, rollback, reconfiguration or removal also decorates the app's
existing icon. Never let a late ticket undo the server's progress or result.

Overlay progress on the affected icon. While waiting for a measurement use an
indeterminate bar, including an accessible label without an invented percent.
Honor reduced motion. Leave actions that could start conflicting work
unavailable. On success show the installed app or remove it as appropriate.
On failure let the user read the job log and retry. Use the server's current
app state after rollback. No job should require a manual page refresh.
