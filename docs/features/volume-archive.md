# Archive files to an external volume

## Goal
Let an owner keep a verified second copy of finished files without removing the original or
turning an unplugged disk into a directory on the system drive. This complements backups.

## Using it
In Settings → Automations, choose a time or interval and **Archive files**. Enter a subfolder
in Media, Photos, Videos, Music, Documents or Downloads, a minimum age of 1–3650 days since
last modification, and a mounted ext4, XFS or F2FS external volume with a filesystem UUID. The host needs a Linux kernel supporting `openat2` and anonymous temporary files. For example, use
Media/Trips, 30 days and a daily run at 03:00. Run Now uses the same checks. The destination
is Volumes/&lt;volume&gt;/LarOS Archive/&lt;source&gt;. Open it in Files for manual review.
Originals are retained indefinitely, including after successful verification.

## Boundaries
- Administrators only. The existing automation store persists the rule and last outcome.
  Scheduled transfers use a separate minute loop so they cannot delay reminders or app actions.
  Each run checks the current mount, UUID and device, the backup plans and container mounts.
  Refuse unavailable storage and overlapping app or repository paths. Never mount a disk.
- Do not follow links, descend into hidden folders or nested mounts, or copy hardlinks,
  special files, unfinished downloads or known application and repository directories.
- Stream eligible files to private staging on the target, flush and read back for SHA-256
  verification. Publish only stable files under a new name at their relative path without
  replacing anything. An existing matching file counts as verified. A conflict, changed file,
  full or missing disk fails the run. Files already published remain for the next run.
- Limit concurrent archive jobs and traversal depth. Fail on safety limits and report the
  failure through the existing task notification. The next scheduled run retries. Until
  verified, assume the source may be the only copy. This is a file copy, not a snapshot,
  history of edits, or guarantee against subsequent changes to either volume.

## Checks
Cover rule validation and persistence, age filtering, second runs, changed sources, differing
targets, disk identity and unsafe paths. Verify the form at touch and desktop widths.
