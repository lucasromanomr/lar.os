# Previous versions in Files

An administrator can choose **Previous versions** on one regular file. The sheet
chooses a likely backup plan and lets the owner switch plans, including plans
whose selection changed since a copy was made. For each snapshot containing
the file it shows the local date, time and file size, newest first. A snapshot
can contain the same bytes as another. Renames do not carry history across
paths. The sheet explains a missing backup engine, no plans, no matching
copies, a busy repository and a failed request separately.

**Restore a copy** writes just that file, under its original name in a fresh
folder at the top of Files. The folder name starts with `Restored` and includes
the short snapshot ID. Nothing at the source is replaced. The owner can open
the new folder with the copy selected. On failure the sheet allows a retry.
Members do not see the action. The server enforces the same restriction on both
routes through the administrator-only backups group.

## Boundaries

- `GET /api/v1/backups/plans/{id}/versions?path=...` lists the snapshot ID,
  timestamp and byte count. `POST /api/v1/backups/plans/{id}/snapshots/{snapshot}/file`
  accepts `{ "path": "Documents/notes.txt" }` and returns the relative path to
  the finished copy. Neither accepts a destination, an absolute source or
  repository credentials.
- Only local Files and explicitly backed-up file or folder snapshots qualify.
  Their recorded root must agree with their tag and the current Files root.
  Settings, app backups, symlinks, directories and aliases are excluded.
  The source must still be a regular file at the same path.
- Match only the literal path, including names containing pattern characters.
  Recheck snapshot membership and the exact regular file at restore time.
  A missing or pruned version fails without writing anything.
- Reuse the exclusive backup slot to avoid retention and restore races. Stream
  restic's binary output directly into a private temporary folder, check the
  exit status and byte count, and publish with an atomic no-replace rename.
  The destination never follows a client-supplied path or an existing share.
