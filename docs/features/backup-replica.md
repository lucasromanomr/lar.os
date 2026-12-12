# Second backup on Google Drive

An administrator opens a saved plan in Settings › Backups, chooses **Keep a copy
in Google Drive**, selects a writable connection, and chooses how many recent
copies of each item to keep there. The default is off. Only future successful
runs of this plan are sent, including manual runs. A failed or interrupted local
run never starts a new transfer. Local and remote results are reported separately.

## Storage and recovery

Every connection of a plan gets its own randomly named repository inside
`LarOS Backups`. The server uses restic copy over rclone with the original plan
password. It streams encrypted data to the destination without staging a tar
archive or requiring a mounted drive. The server supplies both the relative path
and the connection configuration. A browser cannot submit a remote path or token.
A separate retention rule keeps 1 to 100 recent snapshots per item in that
repository. It never prunes the source or a previous destination. An automatic
copy uses a different format from a [manual archive](backup-exports.md).

To recover, mount the drive or download the entire repository folder. In
Backups, select **Recover from an existing backup**, choose that folder and enter
the original password. Pick an item and recover it into Files. The Drive copy
can have a different snapshot id from the original.

## Failure and cancellation

A successful run queues its snapshot ids in the same database write that marks
it complete. Sending uses the same reservation as backups, restores and exports.
Each completed item leaves the queue separately. If the server stops between
the cloud write and the local acknowledgement, restic recognizes a repeated
copy of the same snapshot. Failures leave the local result unchanged, produce a
notification and retry after 30 minutes while the server is idle. An administrator
can retry early. An expired local copy is counted separately and left out of
further attempts. Configure local retention for the longest expected outage.

Disable the option before changing accounts. Disabling it or deleting a drive or
plan cancels queued work. Already transferred repositories stay on the drive.
Save the folder name and password before disconnecting. Settings transfer does
not enroll another machine in automatic Drive uploads.

## Admin API

- `GET /api/v1/backups/plans/{id}/replica` returns the destination and progress, or null.
- `PUT /api/v1/backups/plans/{id}/replica` enables the policy with `driveId` and `keepLast`.
- `DELETE /api/v1/backups/plans/{id}/replica` disables it and clears the queue.
- `POST /api/v1/backups/plans/{id}/replica/retry` schedules pending items immediately.
