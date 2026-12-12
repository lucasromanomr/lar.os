# Moving an app's managed data

From the advanced settings of a running app, an administrator can choose a mounted ext4
partition under Files → Volumes. The confirmation explains the interruption, the folder
that moves and the copy that stays behind. The server selects the paths. It accepts a
filesystem UUID, never a host path.

- This first move is for the app's own `AppData/<id>` tree. Media libraries, binds
  elsewhere and named Docker volumes stay where they are. A second move and deleting
  relocated data as part of uninstall are unavailable. A regular uninstall keeps the
  location for a reinstall with the same app id.
- A reconfiguration job excludes other jobs on the same app and takes the same reservation
  as backups and restores. It requires running containers, a managed bind and an eligible
  mounted local disk distinct from the source. It checks space before taking the project
  down. The containers are stopped without deleting any volumes.
- Copy to a new private folder. Reject links, special files, nested devices, extended
  attributes and unsafe modes. Keep ownership, modes and modification times. Verify the
  copied contents against the source before switching. Never delete the original or an
  incomplete destination. A failed copy or restart brings the old project back up. If
  recovery itself fails, show a separate error and leave both copies for inspection.
- Keep the storage choice in the server's private data. Future launches map managed binds
  onto the verified disk only, using Compose's long syntax with host path creation off.
  Missing or replaced storage blocks launches from LarOS and app backups. Remount the
  same filesystem at the same mount point before starting the app after a reboot.
- Start and Restart also check the actual container mounts of a moved app and its
  required dependencies. If no bind uses the active folder or any still uses the old
  folder, inspect the move and the containers before retrying. Stop remains available.
  Permission repair holds the same per-app reservation as a move, backup or restore.
- Backups of the app include the active managed tree, the private location record and any
  named volumes. A settings-only backup remains settings-only. The original is left in
  Files until an administrator verifies the app, confirms a new backup and removes it.
  After a power interruption inspect the job, storage and containers before retrying.

Recovery points use the same disk and data selection as app backups. Restore a copy
from before a move or from a different location to a separate folder. A live restore
never replaces the server's disk choice. A settings-only copy of a relocated app
keeps the logical definitions and omits the rendered Compose file with its disk path.
For a shared library, select a folder inside a disk. Whole disks and relocated app
directories are private to prevent accidental sharing of a database.
