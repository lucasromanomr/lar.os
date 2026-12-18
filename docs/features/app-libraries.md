# Libraries shared with apps

## Install

An administrator installing a Store app can choose one existing folder from Files. If
the recipe has an identifiable main service and the target is free, the plan names
that service. The picker starts closed. Picking a library adds one read-only bind
at `/laros-library` on that service. A separate control allows writing. Other
permissions requested by the recipe still apply. Select this location inside the app
when configuring its media library.

The request uses a relative Files path and the service shown in the plan. The server
checks both again and refuses the Files root, private home folders, app data, links,
missing folders and files. A changed or incompatible service cannot inherit access
from the previous plan. The mapping is an ordinary extra folder in the installed
app's advanced settings. Removing it there and saving revokes access. Removing the
app leaves the library in place. A separate backup of the library is necessary.

After an interrupted install, choose the library and enter the environment variables
again. Only the new request can grant library access or supply initial variables.

## Files

Get Info shows administrators which installed apps mount an item or any path inside
it. The server reads the effective Compose files on demand. Stopped apps still need
their folders. A second app keeps the folder protected after the first disconnects.
Renaming, moving or trashing the mount or an ancestor through Files fails with a
conflict, including in member views. Members do not receive names of installed apps.
Changes to individual items inside a library still follow normal Files permissions.

The protection covers mounted paths recorded by LarOS. Changes from outside Files
(such as a shell or a network share) bypass it. Keep the selected disk connected.
The check is performed at operation time and cannot lock out an external process
changing a path while a Docker operation runs.
