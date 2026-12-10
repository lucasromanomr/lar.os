# Volumes

One list of the external storage that appears under `Volumes/` in the files
root, so other features (imports, the Files sidebar) don't need to know where
each kind comes from.

## Sources

- **USB** (and SD cards): partitions the disks feature mounted under
  `<files root>/Volumes/<label>`. Sizes come from the same `lsblk` read.
- **SMB / NFS**: every saved remote mount (see `remote-mounts.md`). A mount
  counts as mounted only when its mount point is in the live mount table, so a
  stale record after a reboot shows as not mounted. Sizes come from
  `statvfs(2)`, run on its own thread with a 2-second deadline: a dead
  network server must not hang the list, it just shows no size. A call stuck
  in the kernel keeps its thread, so a path is never asked again while its
  call hangs and at most 8 calls are outstanding; past that, sizes are unknown.
- **Cloud**: every saved cloud drive (see `cloud-drives.md`). It counts as
  mounted only when its rclone mount is in the live mount table *and* its
  rclone process is running (a FUSE mount left by a dead process is not
  usable). Sizes are what rclone reports for the account's quota.

## API

`GET /api/v1/volumes` (session required), sorted by name, case-insensitive:

```json
[
  { "name": "Camera", "path": "Volumes/Camera", "kind": "usb", "mounted": true, "totalBytes": 64000000000, "usedBytes": 12000000000 },
  { "name": "NAS", "path": "Volumes/NAS", "kind": "smb", "mounted": false, "totalBytes": null, "usedBytes": null }
]
```

- `path` is relative to the files root and can be passed to the files API or
  used as an import source.
- An unmounted network share shows the path it will have once mounted.
- `kind` is `usb`, `smb`, `nfs` or `cloud`.
