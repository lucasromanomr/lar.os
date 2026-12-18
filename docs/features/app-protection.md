# Recovery points before app updates

Administrators can require a consistent backup before changing an installed app's image.
The policy is off by default. It applies to Store and custom updates, scheduled app
updates and the image tag fields in app settings. Editing Compose by hand, changing
files outside LarOS and operating Docker directly are outside this policy.

If the safety copy for a recovery fails, its error identifies the failed check
with a short, fixed label. It carries no command output, credentials or paths.

## Choosing protection

- The app's settings show the paths a copy would include and the external mounts it
  leaves out. Review those mounts separately. This feature protects the app's managed
  data and configuration, including named volumes. External databases and libraries
  require their own backup.
- Choose an existing backup plan that includes this app with data. Only this app is
  copied. The plan's password, destination and retention still apply. The app is
  stopped for this copy even when the plan allows live backups.
- If the plan is removed or stops covering this app, updates remain blocked until
  an administrator chooses a valid plan or explicitly disables protection.
- The update first reserves the app and backup activity. Before pulling, replacing
  Compose or committing new tags it records the original images, stops a running app,
  copies and checks the resulting snapshot identity and paths, then restarts the
  original app. A failed copy restores the previous running state and fails the job.
  An unreachable engine, incomplete service inventory, unavailable exact images or
  a concurrent backup also block the change. Missing, redirected or shared managed
  paths and partial copies block it too. A stopped app stays stopped on failure.
- If LarOS shuts down during a copy, the next startup tries to restart only the
  same containers that were running before it. Check the app manually if Docker
  was unavailable at startup. Interrupted data replacement never triggers this retry.

## Recovery

The latest recovery points link a plan, snapshot, timestamp, version, exact image
digests and fingerprints of the accepted configuration. Compose text and environment
values remain inside the encrypted copy. Points refer to snapshots in the plan's
repository. Retention, deletion or loss of the disk can make them unavailable.
LarOS checks the repository again before recovering. A dedicated restic tag
distinguishes these recovery points from ordinary app snapshots. The Backups
page can export a point or recover it to a separate folder. Only the app's
protection panel can put it back in place, after checking the image and data.

An administrator can recover a point into a separate folder in Files even when
Docker is unavailable. This leaves the live app alone. Protect that folder because
it can contain app credentials.

Offer an assisted in-place option only for the latest compatible point. Require
a matching app, original configuration, permissions, exact images, unchanged paths,
one private managed data folder and no uncovered mounts. Never use a repository's
path or Compose file as instructions to run. Recheck before writing. A new backup
of the current state and explicit confirmation are required. Keep newer data beside
the restored folder, pin the previous images, and turn off automatic updates so
a successful recovery stays put. If checks fail, use separate recovery. No data is
automatically reverted when an update fails.

## Container state

Docker can acknowledge a start or stop before its list of containers reflects that
change. Wait briefly for the same project and container IDs to settle. Never repeat
the command in that interval. Changing the container set, a timeout or a process
that stays in transition blocks the next step. A stopping process is not safe to
copy. A protection error should preserve the name of the failed check even when
the failure happened before applying a tag.
