# Starting related apps

An administrator can record what another app needs in Apps → Settings → Dependencies.
This is useful when a database and its clients are separate installations. A link only
coordinates a manual Start or Restart through LarOS. It does not connect networks,
copy secrets, alter a Compose file or change Docker's restart policy. The Docker daemon
continues to own host boot and crash recovery.

- Pick an installed app or search the compatible Store catalog. Explain which choices
  are required, optional, missing or still waiting for authorization. A missing Store item
  opens its usual detail page so the administrator can review permissions and install
  it separately. Saving a link never installs anything. Incompatible external recipes
  that require another server's private integration remain excluded.
- Optional items are informational. They never block or start anything. For a required
  item an administrator must explicitly authorize startup once the item is installed.
  A missing or unapproved requirement prevents starting the dependent. Removing an app
  deletes its outgoing rules and revokes incoming grants even if its id gets reused.
- Commit each editing session atomically. Reject duplicate edges, self links, cycles
  including optional edges, more than 16 links per owner or a chain exceeding 32 apps.
  Invalid edits leave the previous rules intact.
- Before a manual start or restart, check all required installations and grants, then
  visit prerequisites in dependency order. Shared prerequisites run only once. Only
  stopped or newly created containers receive a start command. Never restart a running
  dependency, unpause a paused one or interfere with Docker restarting it. Wait until
  every container is running and any Docker health checks are healthy. With no Docker
  health check the available signal is the running state.
- Show the prerequisite being awaited. All prerequisites share a 30 second waiting
  budget. A timeout or failure identifies the blocked app and keeps the requested
  service untouched. Previously started dependencies stay running because another
  app may use them. Stop never starts or stops another app.
- Only authenticated administrators can inspect or change these rules. The API
  accepts validated app ids and flags, never a shell command, host path or URL.
