# Portable backups

A saved plan can export one existing snapshot, even if later runs have added more
copies. Under Settings › Backups, open the plan, then choose Download encrypted
copy or Send to Google Drive on a snapshot. An administrator needs the original
backup password to read either file. The password is never part of the download
URL, API response, process arguments or file name.

Each export creates a new encrypted restic repository in private temporary
storage and copies only the selected snapshot. It never restores plaintext data.
The server needs free temporary space for that repository and its uncompressed
tar archive, roughly twice the size of the selected data. Export preparation
uses the same exclusive slot as copies and restores. Downloads stream from disk.
The temporary files are removed when the operation completes or is abandoned.

Google Drive uses the account already connected through Cloud drives. Select a
writable drive and confirm the transfer. LarOS sends the encrypted file directly
through rclone to the drive's `LarOS Backups` folder. No writable mount is
required. A disconnected or read-only drive cannot receive an export. Drive
failure never modifies the source snapshot. A manual export does not enable
periodic uploads. For scheduled remote copies, choose a folder on the mounted
drive as the backup plan destination.

To recover, extract the archive to a fresh folder. Open the enclosed repository
in Backups with the original plan password, or run `restic -r <repository> snapshots`
and restore the listed copy. Restic may assign a new snapshot ID during copying.
Each item is independent, so export each item needed for recovery.
