# Choosing a Docker image tag for an installed app

Open Apps, select an app and choose **Image tags** under Running version or Settings.
The same page is available in the app's settings sheet. It lists each Compose
service and its default tag. A service without an explicit tag follows Docker's
`latest` default. A digest, a dynamic reference or a service without a usable
image is read-only. If the app pins exact builds, open Runtime, select Follow tag
and save before editing tags.

Enter just the tag, such as `1.5` or `latest`. This keeps the image repository
unchanged. Setting an override even to today's default makes that choice explicit.
Clear the field or choose **Use Compose** to inherit the file again. Saving sends
only the resulting list of overrides, preserving other services. The original
Compose file and unrelated settings stay intact. LarOS downloads missing images
before restarting the app. A failed download restores the previous settings.

A moving tag can change when the publisher ships a new build. Even a version
tag does not guarantee immutable bytes. Use build pinning when an exact build
matters. Check the publisher's upgrade notes and back up important data before
switching versions. A settings rollback cannot reverse database migrations.

The settings footer shows a pending save, reports request errors and acknowledges
immediate changes. When a save starts a job, the footer follows that job's ID,
including download, startup and rollback. Only a successful job earns a saved
confirmation. The sheet reads the server's settings again when the job ends.
Closing the sheet does not cancel a job. Its progress and log remain in Apps.
