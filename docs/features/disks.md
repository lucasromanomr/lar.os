# Disks

## Goal
Show the physical disks attached to the server (NVMe, SATA, SD card, USB flash drive or external hard drive), the health of each one, and warn when a disk starts showing signs of failure. It also lets the user mount and unmount removable disks so their contents show up in the Files app.

Space usage of mounted file systems stays with the System monitor (`/api/v1/system/metrics`). This feature is about the device itself: model, serial number, partitions and health.

## Routes
All of them live under `/api/v1/disks` and require a session.

| Route | What it does |
|---|---|
| `GET /` | Lists the disks with their partitions and the last known health (read by the background task). |
| `GET /{name}/health` | Reads a disk's health right now (runs `smartctl` once). |
| `POST /{partition}/mount` | Mounts a partition of a removable disk under `Volumes/`. Responds with the mount point. |
| `POST /{partition}/unmount` | Unmounts a partition mounted by LarOS and removes the empty folder. |
| `GET /alerts` | Recent alerts (the 100 newest), with the dismissed flag. |
| `POST /alerts/{id}/dismiss` | Marks an alert as seen. |

### List
```json
{
  "checkedAt": "2026-12-10T18:00:00Z",
  "disks": [{
    "name": "sda", "model": "WD Elements", "serial": "WX1234", "sizeBytes": 2000398934016,
    "transport": "usb", "rotational": true, "removable": false, "system": false,
    "partitions": [{
      "name": "sda1", "fsType": "exfat", "label": "Photos", "uuid": "1234-ABCD", "sizeBytes": 2000396836864,
      "mountPoint": "/DATA/Volumes/Photos", "totalBytes": 2000000000000, "usedBytes": 500000000000
    }],
    "health": { "status": "warning", "temperatureCelsius": 41, "powerOnHours": 12000,
                "attributes": [{ "name": "reallocatedSectors", "value": 8 }],
                "issues": [{ "code": "reallocated_sectors", "severity": "warning", "value": 8 }] }
  }]
}
```
`health` is `null` until the first read finishes. `checkedAt` is `null` in the same case. `system` marks the disk that holds the system root, LarOS's data or the files root.

## Behavior

### Which disks show up
- They come from `lsblk` in JSON, with sizes in bytes. Only devices of type disk are included; partitions appear inside their disk.
- Left out: memory and compression devices (`zram`, `ram`), files mounted as disks (`loop`), the internal eMMC areas (`mmcblkNbootN`, `mmcblkNrpmb`) and empty readers (size 0).
- Names that are not only lowercase letters and digits (for example LVM or encrypted volumes) are ignored; such partitions cannot be mounted by LarOS.
- A flash drive formatted without a partition table (the file system takes the whole disk) shows up with a partition named the same as the disk, so it can be mounted the same way.
- Transport: `nvme`, `sata` (includes `ata`), `usb`, `sd` (`mmcblk*` names) or `other`.
- Old versions of `lsblk` write numbers and booleans as strings; both forms are accepted. When `MOUNTPOINTS` is unavailable, LarOS uses the older columns and reads the other mount points with `findmnt`. Filesystem usage is unknown when the size and usage columns are unavailable.

### Health
The state comes from SMART (`smartctl --json=c --all /dev/<disk>`) and is translated by pure domain rules:

| Situation | State |
|---|---|
| SMART overall test failed | failing |
| ATA attribute currently below the vendor threshold | failing |
| Reallocated sectors > 0 | warning |
| Pending sectors > 0 or offline uncorrectable > 0 | warning |
| NVMe: critical warning for degraded reliability or read-only | failing |
| NVMe: other critical warning bits (spare, temperature, volatile memory) | warning |
| NVMe: available spare below the threshold (or below 10% if the threshold is 0) | warning |
| NVMe: wear ≥ 90% | warning; ≥ 100% failing |
| NVMe: media errors > 0 | warning |
| Temperature ≥ 55 °C on an HDD or ≥ 70 °C on an SSD/NVMe | warning |
| None of the above | healthy |

For NVMe, the critical-warning bits decide: `smartctl` reports the overall test as failed whenever any bit is set, so that verdict is not counted on its own.

- The final state is the worst among the issues found. Each issue becomes an entry in `issues` with a code (the user-facing text lives in the interface, translated).
- SD cards and eMMC have no SMART: the state is `unknown` with the reason `no_smart`. This is not an error.
- Flash drives and USB adapters that do not pass SMART through: LarOS retries with `-d sat`; if that still fails, the state is `unknown` with `smart_unsupported`.
- A disk with no overall test result and no known details: `unknown`.
- The `smartctl` exit code is a bit set. Only bits 0 and 1 (invalid command, device could not be opened) count as a read failure; the others (disk failing, errors in the log) are informational and the JSON output is read normally.
- Without `smartctl` installed: `GET /{name}/health` responds 503 (`unavailable`) and the list shows `unknown` with `smart_tool_missing`. The server keeps working.

### Background monitor and alerts
- A background task reads SMART for every disk at startup and then every 6 hours, one disk at a time, and keeps the result in memory. The list never runs `smartctl`: it only reads that last result.
- When a disk's state gets worse than its last known state (healthy → warning, warning → failing, healthy → failing), LarOS writes an alert to the `disks_alerts` table and logs a warning. The future notification center reads from that table.
- `unknown` never raises an alert and does not erase the last known state: a disk in warning that fails one read and comes back in warning does not raise a repeated alert. The last known state is kept apart from the shown reading, so healthy → unknown → warning still raises an alert.
- If writing an alert fails, the last known state does not move: the next check tries again, while the list already shows the new reading.
- After a server restart, the last known state comes from that disk's most recent alert; so a disk that was already in warning does not raise an alert on every restart.
- Disks are identified by name (`sda`, `nvme0n1`). If a USB disk changes name between reads, it counts as a new disk.
- `GET /{name}/health` reads again on the spot, but neither changes the background task's result nor raises an alert.
- The task ends together with the server (shutdown signal); a running `smartctl` is terminated.

### Mount
- The client sends only the partition name, never a path. The name must be lowercase letters and digits (`^[a-z0-9]+$`, up to 32 characters) and must exist in the current `lsblk` list.
- Only partitions of removable or USB-attached disks. Any other disk responds 403.
- Never partitions of the disk that holds `/`, `LAR_DATA_DIR` or `LAR_FILES_ROOT` (403), even if it is USB. Every mount point counts (`lsblk` `MOUNTPOINTS` or the `findmnt` fallback, including bind mounts and Btrfs subvolumes) and so do devices stacked on a partition (LVM, LUKS, RAID), so the system disk is recognised however `/` reaches it.
- The partition must have a known file system: ext2/3/4, btrfs, xfs, f2fs, vfat, exfat, ntfs, ntfs3 or hfsplus. Others (swap, LUKS, LVM) respond 400.
- An already mounted partition responds 409.
- Target: `<LAR_FILES_ROOT>/Volumes/<label or name>`. The label is sanitized: `/`, `\` and control characters become `_`, surrounding whitespace and leading dots are removed, at most 64 characters; if what is left is empty, `.` or `..`, the partition name is used. If the folder already exists, it tries `Photos 2`, `Photos 3`... up to 99.
- Options are always `nosuid,nodev,noexec`: nothing on the external disk can become a privileged program on the server.
- If `mount` fails, the created folder is removed.
- The folder is held by descriptor from its creation to the mount, so Files cannot swap `Volumes` or the new folder for a symlink in between (see "Mount folders held by descriptor" below).
- Two mounts never run at the same time: mount and unmount go through a single lock, and the state is read again after taking the lock. Two requests for the same partition result in one mount and one 409.

### Unmount
- Same name rules and the same disk rules as mounting: an internal disk or the system disk responds 403 even when mounted under `Volumes`. The partition must be mounted, and the mount point must be directly inside `<LAR_FILES_ROOT>/Volumes`; anything else (root, internal disks, mounts made outside LarOS) responds 403.
- A busy disk responds 409.
- The unmount is a `umount2` call with `UMOUNT_NOFOLLOW` on the folder reached through the held `Volumes` descriptor, so a symlink in place of `Volumes` or of the folder never makes LarOS detach some other mount of the machine.
- After unmounting, the folder is removed if it is empty.

### External processes
- `lsblk`, `smartctl` and `mount` run with separate arguments, no shell, and a timeout (10 s for `lsblk`, 60 s for `smartctl`, 30 s for mount; the unmount call gets 30 s too). Once the limit passes, the process is killed and the response is an error.

### Mount folders held by descriptor
Files can rename, delete and create anything under the files root, `Volumes` included, while a mount runs as root. A check on a path followed by `mount <path>` would leave a window in which the path is swapped for a symlink and the mount lands outside the files root. USB disks, network shares and cloud drives therefore share one rule:
- The files root (configuration) is opened as is; `Volumes` is opened from it with `O_NOFOLLOW | O_DIRECTORY`, and the mount folder is created with `mkdirat` and opened the same way from that descriptor. A symlink at either step is refused.
- `mount(8)` inherits the folder as descriptor 3 and gets `--no-canonicalize` with the target `/proc/self/fd/3`. The kernel follows that link to the very folder that was checked, whatever its path has become. `mount.cifs` changes into that folder and mounts on `.`, so network shares over SMB get the same guarantee.
- Unmounting and removing the folder go through the held `Volumes` descriptor (`umount2` with `UMOUNT_NOFOLLOW`, `unlinkat`).
- Known limit: helpers that turn the target back into a name before mounting (`mount.nfs`, `fusermount3` for rclone, `ntfs-3g`) re-resolve the path once, inside the helper. The window shrinks from "check, then run the tool" to that helper's own resolve-then-mount; for cloud drives it also covers every restart of rclone, which reuses the held folder (`/proc/<pid>/fd/<n>/.`, as `fusermount3` cannot inherit descriptors from rclone). A cloud drive that lands elsewhere is not taken as ready (the mount table must show it at the folder), so the attempt fails and rclone is stopped.
- A missing program responds 503 (`unavailable`).
- Only one `smartctl` runs at a time across the whole server: repeated health requests queue up instead of each opening a process.
- Mount and unmount run to the end even if the browser gives up on the request midway, so no empty folder or stuck lock is left behind.

## Edge cases
- Disk removed between the list and the request: 404.
- Label with `../` or `/`: `../etc` becomes `_etc`, `a/b` becomes `a_b`; the name never leaves `Volumes/`.
- A folder with the same name that is a symbolic link is never reused: LarOS always creates a new folder.
- Old `smartctl` without `--json`: the read fails as an external error (500) and the list shows `unknown` with `smart_read_failed`.
- Disk in standby (spun-down HDD): the read wakes the disk up. Avoiding that is left for later.
