# Apps (Docker)

## Goal
Run, watch and maintain the server's apps (Jellyfin, Immich, Home Assistant...) in Docker containers, as easily as on a phone: install with one tap, see whether an app is up, open it, update it without fear and remove it without leaving junk behind. This document covers the app engine; the catalog is described in [`store.md`](store.md).

## LarOS's decisions
1. **Docker through its API, straight from Rust.** Listing, starting, stopping, restarting, logs, CPU and memory use, pulling images and tagging go through the Engine API over the local socket (the `bollard` crate). No process spawned per click. If Docker is not reachable when LarOS starts, the client is created again on the next call instead of staying broken until a restart.
2. **`docker compose` only to bring projects up and down.** Networks, volumes and `depends_on` are Compose's job; LarOS runs `docker compose -p lar-<id> -f <file> up -d --pull never --wait` and `down` as a process with separate arguments (never `sh -c`).
3. **LarOS pulls the images itself.** Before `up`, each image is pulled through the API with real per-layer progress (bytes downloaded and extracted). At most **2 pulls at a time** for the whole server, so the Pi's SD card or SSD is not saturated.
4. **One job per operation.** Install, update and remove run as background jobs. Each app has a lock: a second operation on the same app answers `Conflict` until the first one ends. Progress goes out on a broadcast channel and reaches the UI over SSE at `/api/v1/apps/events`.
5. **Updates that roll back.** Before updating, every image in use gets the tag `lar-rollback/<id>-<service>:prev` and the current compose is copied to `docker-compose.prev.yml`. If the app does not come up (`--wait` fails or times out), LarOS goes back to the previous compose and images on its own. The last previous version is kept for a **Roll back** button. Known limit: if the app migrated its own database in the new version, restoring the image does not undo that migration.
6. **Permissions before installing, denied by default.** The compose file is read and the user sees what the app asks for: host network, privileged mode, devices (`/dev/...`), access to the Docker socket, folders outside `AppData`, and published ports. Host-level power is refused unless the user approves it; see "Approving host-level power" below.
7. **Knowing when an update exists.** For store apps, the installed version is compared with the catalog's. For moving tags (`latest`, `stable`, `main`...), the local digest is compared with the registry's once a day in the background, and the result says it is a new build of the same tag, not a new version.
8. **State from events, not polling.** The app list reads Docker when it is requested; for live updates LarOS listens to Docker events (started, stopped, died, health) and forwards them on the same event stream, instead of polling every few seconds.

## Where things live
- Final compose: `<LAR_DATA_DIR>/apps/<id>/docker-compose.yml` (plus `docker-compose.prev.yml` after an update). Written atomically; a symlink in the way is refused.
- Compose project: `lar-<id>`. Only projects with this prefix **and** a database record are LarOS apps; everything else shows up as "other containers".
- App data: `<LAR_FILES_ROOT>/AppData/<id>/` (with `LAR_FILES_ROOT=/DATA`).
- Record: table `apps_installed` (id, name, icon, web port and path, source, version, install date).

## Rules
- `AppId`: lowercase letters, digits and inner hyphens, 1 to 63 characters. It becomes a folder and project name, so it never carries `/`, `..` or spaces.
- App source: `store` (with the catalog id), `custom` (the user's own compose) or `imported` (adopted from another system, with its source identifier).
- App state, derived from the project's containers: `running` (all running), `stopped` (none), `partial` (some), `restarting` (one restarting, usually a crash loop), `missing` (recorded but no container), `unknown` (Docker is down).
- Start follows container creation order (Compose creates dependencies first); stop follows the reverse order.
- Logs merge the output of all the app's containers, each line tagged with its service and whether it came from stdout or stderr; `tail` from 1 to 5000 lines (default 200).
- CPU use is "% of one core" (4 busy cores = 400%), computed like `docker stats`; memory excludes the file cache the kernel can reclaim.
- Network use is the bytes each container received and sent since it started, summed over its interfaces and then over the app's containers. A container on the host network (`network_mode: host`) has no counters of its own, so its traffic is unknown (`null`), never 0; an app whose containers are all like that has `network: null`. The counters restart at zero with the container. Speeds are not computed here: the Monitor divides the change between two readings by the time between them (see [`system-monitor.md`](system-monitor.md#apps)).

### Installing
- **Rendering.** Store and custom files get the same substitutions, and only for names the LarOS knows (`$AppID`, `$PUID`, `$PGID`, `$TZ`; any other `$VAR` is left for Compose): `PUID`/`PGID` come from `LAR_APPS_PUID`/`LAR_APPS_PGID` (default 1000) and `TZ` from the host; in store files a `TZ` a service declares empty gets the host's zone too. Bind sources under `/DATA` move under `LAR_FILES_ROOT`. Named volumes, including `external: true` ones a migration keeps, are written as given.
- **Ports.** The ports in use are those the host listens on (`/proc/net/tcp*`, `udp*`) plus every port a container publishes. A clash is a conflict with a suggested free port (the next free one, wrapping to 1024). Store installs take `ports: { "8080": 8090 }` to move a port; an install with an open conflict answers `409` with the suggestion in the message. Custom apps are never moved: a clash is `409`.
- **Checks done before answering `202`**: the app exists in the catalog, runs on this processor (`arm64` on the Pi), is not installed yet, has no job running, its compose parses (at most 1 MiB, a non-empty `services` map) and its ports are free. Custom apps also need a name of 1 to 64 characters, an `http(s)` icon link (or none) and a web path starting with `/`.
- **The job**: create `AppData/<id>` → pull every image (progress per layer, 2 pulls at a time server-wide; an app imported from another system only pulls images missing from the machine) → write the compose → prepare the data folders (see [Data folder owners](#data-folder-owners)) → `up --wait` (300 s) → save the record. If anything fails, the project is brought down, the compose folder removed and the data folder deleted only if this install created it.

### Variables at install
- **What the plan shows.** `GET /plan` lists every variable of the rendered store file: its services (a variable several services declare alike is one row), the catalog's value, the catalog description and `need`: `set`, `missing` (blank, a bare list entry, or a `$NAME`/`${NAME}` with no default left after LarOS's own variables) or `generated`.
- **What the install sends.** Only the values the user changed, as `env: [{ service, name, value }]`. They are checked like the variable settings (valid names, at most 4096 bytes, no duplicates, known services) and saved as the app's variable settings before the job starts, so the first `up` already runs with them, and later updates keep them. Nothing is logged with a value; `Debug` hides values.
- **Generated secrets.** A variable left blank whose name is exactly one of `JWT_SECRET`, `SECRET_KEY`, `SECRET_KEY_BASE`, `SESSION_SECRET`, `APP_SECRET`, `AUTH_SECRET`, `NEXTAUTH_SECRET` or `COOKIE_SECRET` gets 32 random bytes from the OS (`getrandom`) as 64 hex characters, unless the user typed one. The list is short on purpose: keys that encrypt stored data (`ENCRYPTION_KEY`) or come from another service (API keys, tokens) are left to the user, since a new random value on a reinstall would make existing data unreadable. Known limit: a reinstall that keeps the data folder generates a new value too.
- **A failed install** removes the saved variables with the rest of what it created.
- **Notes.** The catalog's `notes` (see `store.md`) are kept with the installed app (`apps_installed.notes_en`, `notes_pt_br`), refreshed on each store update, and shown at the top of the app's general settings with a copy button.

### Updating and rolling back
- Store apps move to the catalog's current file, keeping the host ports the user chose (matched by service, container port and protocol). Other apps pull their images again (useful for moving tags).
- Before anything changes, every image in use is tagged `lar-rollback/<id>-<service>:prev` and the compose file is copied to `docker-compose.prev.yml`. If pulling or starting fails, the job goes to `rollingBack`, the images get their names back, the old file goes up again, and the job ends `failed` with "the update failed and the previous version is back: ...".
- `POST /{id}/rollback` does the same by hand with `docker-compose.prev.yml` (404 when there is none).
- Update check: once a day (first run 5 minutes after start), store apps compare their version with the catalog's, and images on moving tags (see [Moving tags and image versions](#moving-tags-and-image-versions)) compare their local digests with the registry's, unless the app is pinned. An unreachable registry only skips that image. `GET /updates` answers the last result.

### Data folder owners
Docker creates a missing bind-mount folder owned by root, so an image that runs as an ordinary user cannot write to it and restarts forever (OpenList runs as `1001`). LarOS prepares those folders itself, right before every `up`.
- **Which folders.** Only bind sources inside the app's own data folder, `<LAR_FILES_ROOT>/AppData/<id>/` (the folder itself included). Paths with `..`, bind sources elsewhere (`/DATA/Media`, `/var/run/docker.sock`), named volumes and relative paths are never created or touched. A folder mounted by several services takes the owner of the first one in the file.
- **Which owner**, per service: its Compose `user:`, else the image's `Config.User` (from `docker image inspect`). A numeric `uid` or `uid:gid` is used as is; a missing or named group takes the uid's number (`1001` → `1001:1001`). A user name (`node`) cannot be turned into a number without reading the image's `/etc/passwd`, so it gets `LAR_APPS_PUID:LAR_APPS_PGID`. Root (`0`, `root`) or no user at all leaves the folders root's, as Docker would: those images start as root, and the ones that drop to another user (`$PUID` images) set up their own folders.
- **Create.** Every job that brings the app up (install, update, rollback, settings and compose changes) creates the missing folders one segment at a time, each owned by the service's user. A segment that is a link or a file stops that mount: nothing is created through it. A failure here is a warning in the job log, not a failed job.
- **Repair.** Installs (a reinstall finds the old data), updates and rollbacks, and the "Repair permissions" button in the app's settings (`POST /{id}/repair-permissions`) also walk each of those folders and hand every file and folder still owned by `root:root` to the service's user. Entries owned by anyone else are left alone, so data an app chose to own differently is never changed. Links are neither changed nor followed (`lchown`), and an `AppData` or `AppData/<id>` that is a link is refused. Settings and compose changes skip the walk, which can be long on a large folder.

### Custom app sources
"Add custom app" accepts four things and always ends in a Compose file that the user reviews before `POST /custom`:
- **Compose**: pasted as is.
- **Link**: an `https` link to a Compose file (a raw GitHub file, a project's example). The download is guarded because Lar runs as root inside the home network: only `https`, no credentials in the link, every address the host resolves to must be public (no loopback, private, link-local, CGNAT, multicast or documentation ranges, IPv4-mapped IPv6 included), the connection is pinned to the checked addresses so a second DNS answer cannot redirect it, no proxy, at most 3 redirects (each checked again), 15 seconds and 1 MiB in all, and the body must be UTF-8.
- **docker run**: the command people copy from a README, with `sudo`, `podman`, `container run`, quotes, backslash line breaks and grouped short options (`-dit`, `-p8080:80`). It becomes a one-service Compose file through the `lar-compose` library (see its README for the supported options). Unknown options are an error that lists all of them; options with no meaning for an installed app (`--rm`, `--pull`, other networks than `host`/`none`) become warnings. `--gpus` becomes an NVIDIA device reservation.
- **Form**: image, name, ports (`host:container[/udp]`), folders (`/host:/container[:ro]` or a volume name), variables, restart policy and memory limit (MiB, at least 6).

The preview reuses the store's: suggested id (from `--name`, the image, the file's `name:` or its first service), permissions, ports (a taken port is shown; custom apps are never moved, so the user edits the file) and the first TCP port as web port.

### Approving host-level power
An app that requests elevated access requires approval before installation or an update. Review the rendered Compose file each time because a remote catalog can change. Show the exact permissions and request approval again for any new privilege.

- **What counts** (`Permissions::is_elevated`): `privileged: true`; `network_mode: host`; `pid`, `ipc`, `uts`, `userns_mode` or `cgroup` set to `host`; any `cap_add`; `devices` and `device_cgroup_rules`; `security_opt` entries that switch a guard off (`seccomp:unconfined`, `apparmor:unconfined`, `label:disable`...); the Docker socket; and bind mounts of system paths. A system path is anything outside the files root (`/`, `/etc`, `/root`, `/proc`, `/sys`, `/dev`, `/boot`, LarOS's data dir...), the files root itself or its `AppData` folder, another app's data folder, and any path with a `..` segment (paths are compared as text). Bind mounts are read in both the short (`/a:/b`) and the long (`{source: /a}`) form. Also system access, because they reach the host or other apps in ways a plain path does not show: a mount source Compose fills in later or from the home folder (`${HOME}`, `${X:-/}`, `$HOME/x`, `~/.ssh`; LarOS only fills in its own variables, and `$$` is a literal `$`); a named volume whose top-level definition has `driver_opts` (listed by its `device`), a driver other than `local` or `external` set (listed as `volume:<name>`); `volumes_from` and `container:<name>` in `network_mode`, `pid`, `ipc`, `uts`, `userns_mode` or `cgroup` (`service:` stays inside the app); `env_file` and top-level `configs`/`secrets` `file:` paths that are absolute, use `$` or `~`, or climb with `..` (relative paths stay in the app's folder); `build` and `runtime`. `sysctls` and `cgroup_parent` count as security options. Folders of the user's files are listed but do not need approval.
- **Install**: the install sheet (store and custom apps) lists the permissions and keeps Install off until the user turns on "Allow these permissions"; the request sends the listed permissions back as `approved`. The server reads the effective file again (variables filled in, `/DATA` moved, ports chosen) and refuses with `app_permissions_unapproved` unless `approved` covers everything it asks for, so a file edited after the review, or a catalog that changed meanwhile, is never installed on an older consent. Apps a migration imports already ran with those powers on this server and need no approval.
- **The accepted file**: when a job writes an app's original file (`docker-compose.base.yml`), it also writes its SHA-256 (`approval.sha256` next to it). That file is the accepted one.
- **Update**: an update to the accepted file (pulling its images again) needs nothing. Another file needs approval when it has host-level power, or when it asks for anything the accepted file did not. A stored digest that no longer matches the original file (changed outside LarOS) leaves nothing accepted. Apps installed before approvals existed count their current file as accepted, since their permissions were shown at install. The daily check reports `approvalRequired` with the update's `permissions`; the Update button and the app menu then open a sheet with the list and the same switch. Automatic updates hold such updates (`held`).
- **Compose editor**: the user writes the edited file and the check lists what it asks for, so saving it makes it the accepted file.
- Known limit: settings the user adds to an app (devices, folders, the host network) are the user's own choice and are applied on top of the accepted file without another approval.

### App settings
Each installed app has settings kept in the `apps_settings` table; an app without a row has the defaults, which change nothing:
- **Automatic updates** (off by default): the daily check installs the update of an app that has this on, unless the update needs the user's approval (see "Approving host-level power"): a new file for an app with host-level power, or one that asks for something the accepted file did not (privileged, host network, a device, a capability, a folder...). Those stay listed as updates for the user to accept.
- **Restart policy**: `no`, `always`, `unless-stopped` or `on-failure`, or the app's own.
- **Memory limit** in MiB (32 to 1 048 576), or the app's own. Any `deploy.resources.limits.memory` is dropped, because Compose refuses two limits that disagree.
- **Read-only folders**: any of the app's bind mounts (host paths) can be mounted `:ro`.
- **Network**: the project's own network (default); the host network (`network_mode: host`, ports and networks removed); or shared, which adds the external network `lar-shared` (created on demand) next to the networks each service already uses, so apps reach each other by service name.

- **GPU**: `none` (the app's file as written) or `auto`. Lar looks for DRM render nodes (`/dev/dri/renderD*`), the V4L2 codec nodes where the Raspberry Pi's hardware decoders and encoders live (`/dev/video10` and up; `video0`..`video9` are cameras and capture cards and are left out) and media controllers (`/dev/media*`), plus the NVIDIA runtime in `docker info`. `auto` adds each node as a device, the groups that own them (as numbers, so they work whatever the image's `/etc/group` says) through `group_add`, and with NVIDIA a `deploy.resources.reservations.devices` entry for all GPUs. The hardware is looked up again every time the app starts. `GET /gpu` shows what was found; the switch is off when nothing was.

The app's original file is kept as `docker-compose.base.yml`; the file it runs from (`docker-compose.yml`) is that file with the settings applied, so turning a setting off leaves no trace and updates start from the original. Apps installed before settings existed get their base file the first time a setting changes. Changing anything but automatic updates runs a `reconfigure` job: write the new file, `up --wait`, and if the app does not start, the previous settings are saved and applied again and the job fails with the reason. Restart, memory, network and GPU apply to every service of the app (a known shortcut).

### Inspecting an installed app
The first page of settings shows the configured runtime of each service. Restart, memory, network and published ports come from the installed Compose file, with saved LarOS choices identified separately. These are settings, not a live Docker inspection. A change on one page must not turn inherited values on another into overrides. Choosing Compose again, clearing a memory limit or removing a custom entry restores inheritance on save. Only container changes warn about recreation and rollback.

- Web access shows the installed app's HTTP(S) address and lets the user open it in a new tab or copy it. It uses the same address selection as Open. A unique TCP publication matching the installed web port follows a saved override for that service, container port and protocol. Port pairs always read server → container. Without a declared web page or a reliable address, the overview says so instead of guessing from an arbitrary port. Credentials, query strings and fragments are never offered for copying. The address describes configuration, not a reachability test.
- The settings response derives `fileServices` from the same base file used for updates, falling back to the installed file for legacy installations. It exposes editable image tags, supported restart policies, literal memory sizes (including the deploy limit), network categories, validated variable and label names, and references to existing bind entries with their access modes. Dynamic or unsupported values stay unspecified. It never includes raw YAML, environment or label values, credentials, full image references or new host paths in this summary.
- The runtime page distinguishes inherited values from app-wide overrides. Services with an explicit network mode keep it when the shared network is selected. Host networking suppresses published ports. A folder already read-only throughout the base file cannot be made writable by removing a LarOS restriction.
- Ports, variables, folders and labels show Compose entries separately from the editable list. Only the latter goes into a settings patch. Installation notes can contain default credentials and open on request. Only opening the Compose editor requests YAML. Saving still uses the existing server checks, permissions and job rules.

### Advanced settings and compose editor
Next to restart, memory and network, an app's settings hold what the user adds to its containers. The desktop opens them from an app icon's context menu straight at a section.

- **Name and icon** (`displayName`, `iconUrl`): replace the app's own in the app list and on the desktop. A name has 1 to 64 characters after trimming; an icon is an `http(s)` link or a server path starting with `/` (not `//`), at most 2048 bytes. `null` goes back to the app's own. Changing them never restarts the app.
- **Ports**: per service, a container port and protocol published on another host port. The entry rewrites the file's own mapping of that container port (keeping its address) or publishes it when the file does not. Host ports are 1 to 65535, used once per protocol, and must be free: ports the app publishes now are its own, anything else listening or published by another container is refused with `conflict` and a suggestion.
- **Environment**: per service, variables set or replaced in `environment` (map or list form). Names match `[A-Za-z_][A-Za-z0-9_]*`; values are at most 4096 bytes and are never written to logs.
- **Folders**: per service, extra bind mounts in long form. The host path must be absolute, without `.`, `..` or empty parts, and inside the files root or the app's own data folder; everything else (`/`, `/etc`, the Docker socket) is refused. The container path is absolute and not `/`.
- **Labels**: per service, extra container labels. Keys use letters, digits and `. - _ /`; keys starting with `com.docker.`, `lar.` or `io.lar.` are reserved.

Each list holds at most 128 entries and must name services the file has. Values are written with `$` doubled so Compose takes them literally. The lists live in a JSON column (`overrides`) of `apps_settings`; like restart and memory they are applied when the running file is rendered, before the network (so host networking still drops every published port), and any change runs the `reconfigure` job with rollback.

**Compose editor.** The user can edit the app's original file (`docker-compose.base.yml`); settings keep applying on top of it. A check parses the file with the LarOS's variables filled in and `/DATA` moved like at install, makes sure the saved settings still fit it (services, read-only folders) and that new host ports are free, and answers the permissions it asks for, without changing anything. Saving runs a `reconfigure` job: the first edit keeps the file the app came with aside (`docker-compose.original.yml`), writes the new original, pulls missing images and starts the app; if it does not start, the previous files come back and the app starts from them. Resetting puts the kept file back the same way and forgets it. `edited` is true while the kept file differs from the original.

**Updates of an edited app.** A store app whose file the user edited keeps that file on update: the update only pulls its images again, like a custom app, and the store's new file is not applied. Resetting the compose file brings the app back on the store's track, and the next update moves it to the store's current file. This never overwrites the user's work and keeps the rollback simple; the store's version keeps showing as available until then.

**In the interface.** An app's page lists its settings as rows (name and icon, runtime, ports, variables, folders, labels, compose file); each opens one large settings sheet at that part. The sheet has its sections in a column on the left (a strip that scrolls sideways on a phone), a body that scrolls and a footer that stays at the bottom with Close and Save. Each part saves on its own; parts stay mounted while the sheet is open, so a draft on one survives a look at another, and the sheet loads fresh settings every time it opens. Ports, variables, folders and labels are one line per entry on shared columns when there is room, with the labels shown once above the first line, and cards with stacked fields on a phone. The compose editor is tall, monospaced and does not wrap lines. On a wide screen the sheet is up to 960 px wide and 85% of the height; on a tablet it takes nearly the whole width; on a phone it is full screen inside the safe areas. "Add custom app" and the install dialog use the same sheet.

**Context menu.** Every app of the Apps list (sidebar and phone list) has a context menu: right-click, a 500 ms touch hold (the item shrinks a little while held) or Shift+F10 and the Menu key. It offers Open for apps with a web page, Start or Stop, Restart, Settings, Edit Compose, Logs, Update (only when there is one) and Uninstall. Settings, Edit Compose and Logs go through `openAppSettings`, the same entry the desktop uses. Start, Stop, Restart, Update and Uninstall are off while a job runs for the app or Docker is unreachable; the same rule holds for the buttons on the app's page and for "Add custom app".

Known limits: folder paths are checked as text, so a link inside the files root that points elsewhere is followed by Docker; the compose editor accepts any file a custom app accepts, so the permissions shown by the check are the safety net, as at install.

### Choosing a Docker image tag
Each service with a literal image has a default `fileServices[].imageTag` (implicitly `latest` for an untagged image). This is `null` for digests, interpolated references and services without an editable image. The repository and registry port stay in the original Compose file.

`GET /api/v1/apps/{id}/settings` returns the explicit choices in `imageTags`, an array of `{service, tag}`. A settings patch replaces this list only when supplied. Removing an entry restores that service's Compose default. A tag is 1–128 ASCII characters, starting with a letter, digit or underscore and continuing with those characters, dots or hyphens. Reject unknown or repeated services, non-editable references and changes while builds are pinned. Choosing the same literal tag as the default keeps it across catalog changes. Old settings inherit every tag.

The reconfigure job checks for missing images and downloads them with progress before starting containers. A failed pull restores the saved settings and leaves the running app alone. A failed start restores and reapplies the prior settings. Version checks, pinning, Compose edits and updates use the selected tags. A new Compose file must still provide an editable image for every saved tag. Clear incompatible choices before applying that file.

An update saves the original file and the tag choices used to create the rollback aliases. A manual rollback keeps the user's current tag choices. If the user changed one after the update, LarOS never points that new tag at the older build.

### Moving tags and image versions
**Why `latest` shows an update that is not a bug.** A tag like `latest` is a pointer the image's publisher moves whenever they push a new build. Docker resolves it once, when the image is pulled, and the container keeps running that exact build (its digest) until someone pulls again and recreates the container. So "the app runs `latest`" says nothing about what runs: a month later the registry's `latest` is a different image from the one on the server. Systems that only compare digests show a generic "update available" for these apps, which people read as an error because the tag did not change. LarOS shows instead which build runs and that the tag moved.

**Moving or fixed.** A tag with no digit in it names a channel, not a release, and is treated as moving: `latest`, `stable`, `main`, `master`, `nightly`, `edge`, `beta`, `dev`, `alpine`, or no tag at all (Docker reads that as `latest`). A tag with a number (`1.27`, `v2-alpine`, `2024.10.1`) is fixed. A reference with a digest (`image@sha256:...`) never moves.

**The version in use**, for each service, from what is on the machine (`docker image inspect`):
1. the image's `org.opencontainers.image.version` label, when it has one;
2. otherwise the tag, when it is fixed;
3. otherwise the short registry digest (`sha256:ab12cd34`), shown with the tag and the build date when the image records it: "latest · build sha256:ab12cd34, 12 days ago".

**What is newer**, per service, from the daily check:
- `version`: the store's file names another image for the service. The new version is the new tag when it is fixed, else the store's version ("Update to 1.3.0").
- `newBuild`: the service is on a moving tag and the registry's digest for it is not among the local image's digests. The new build's short digest is shown ("New build of latest available"). Its version label or build date cannot be known without downloading the image, so none is shown.

**Image policy** (per app, in Settings → Image updates):
- `follow` (default): the app runs what its tags point to; new builds are reported, and installing the update (by hand, or by the daily round when automatic updates are on) pulls the tag again and recreates the containers on the new build.
- `pinned`: the exact builds running when the policy was set are written in the settings (service → `repository:tag@sha256:...`) and the running file names each image by digest (`image: repository@sha256:...`); the original file keeps its tags. No new builds are looked for, so automatic updates never move a pinned app. A store version update still shows; installing any update by hand pulls the new images and moves the pins to them. A pin made for another image (the app moved to another tag since) is ignored. Images built on the machine have no registry digest and cannot be pinned; an app where no image can be pinned is refused with `invalid`.
- Going back to `follow` drops the pins and renders the original file again, so the app runs whatever its tags point to on the machine (normally the build it was pinned to, until the next update).

Changing the policy is a settings change: it runs the `reconfigure` job, which goes back to the previous settings when the app does not start. Nothing recreates an app outside the update and reconfigure jobs, and both roll back on failure.

Known limit: pins are taken from the image the tag names on the machine. LarOS pulls replacements during update and reconfigure jobs, which recreate the containers right away, so that is the running build unless someone pulled the tag by hand outside LarOS.

### Removing
`docker compose down` (with `--volumes` when deleting data), then the app’s gateway routes, the compose folder and the record; `AppData/<id>` only with `deleteData=true`, and then it is moved to the Files trash (restorable from there), never deleted directly. Named Docker volumes are deleted by `--volumes`. A failed install that created the data folder moves it to the trash the same way.

The uninstall dialog shows known [Cloudflare public names](cloudflare-tunnel.md#uninstalling-an-app). An unavailable lookup does not prevent uninstalling. LarOS attempts Cloudflare cleanup after removing the local routes. If remote cleanup fails, uninstalling continues and the job log names the entries left in **Public names** for another attempt. A local route deletion failure stops the job before the installed app record is removed.

### Jobs and events
- Phases: `queued` → `pulling` → `starting` → `done`, or `rollingBack` and `removing` on those paths; `failed` with an `error`. Progress goes from 0 to 1 and moves in steps of at least 1% so the event stream stays small.
- One job per app at a time (`409` otherwise). The last 50 finished jobs are kept in memory; a job interrupted by a shutdown ends `failed`.
- The interface keeps one shared feed: a `/jobs` reload never undoes a newer update that arrived over the stream while it was on its way, a freshly started job's placeholder never hides what the server already reported, installed apps reload when the stream reconnects, and the mock poller stops when nothing listens.
- `GET /events` streams `job` events (a full job snapshot) and `app` events (`{ appId, action }` from Docker's container events of `lar-*` projects). A reader that falls behind skips events and should reload the lists. Docker's event feed reconnects with a pause growing from 5 s to 5 min.

### Presence
One word per app says what its icon shows, so the desktop, the Dock, the home screen and the Apps window agree. It is folded on the server (`AppPresence`) from the containers and the job working on the app:

| Presence | When |
|---|---|
| `installing`, `updating`, `reconfiguring`, `removing` | A job of that kind runs (a rollback reads `updating`); a running job always wins |
| `running` | Every container runs (also after a failed update that rolled back) |
| `stopped`, `restarting`, `partial` | The containers' state, when the last job did not fail |
| `error` | The record has no containers (`missing`), or the last job failed and the app is not fully running |
| `unknown` | Docker could not be asked |

- An app being installed has no record yet; it still gets a **ghost** entry (`ghost: true`) built from its install job, so the icon appears the moment the install starts. Ghosts come after the installed apps, oldest job first, and disappear when the job ends (a successful install then shows up as a real app).
- Each job carries the app's name and icon (`appName`, `appIcon`, the user's own when set), so a ghost can be drawn without the store.
- `GET /events` sends a `presence` event `{ appId, entry }` after each `job` or `app` event that changes an icon: `entry` is the new `AppPresenceDto`, or `null` when the icon goes away (a removed app, a failed install). A running job's event is folded from the job alone; a finished job or a container action (`start`, `stop`, `die`, `kill`, `restart`, `pause`, `unpause`, `destroy`, `oom`) reloads the list once. Other Docker actions send nothing.
- On the web, `usePresence()` (`web/src/lib/appJobs/usePresence.ts`) gives the overview and keeps it in sync; `presenceBadge(presence)` (`web/src/lib/appJobs/presence.ts`) gives the badge tone, icon and translation key (`presence.<value>`), and `presencePercent(entry)` the progress. The desktop draws a ghost at `GHOST_OPACITY` (45%) with a progress bar and the badge, and gives installed apps the badge while a job runs or when they are not `running`. The context menu's "Install log"/"Progress log" entry opens the Apps window with `openAppSettings(id, "joblog")`.

### Job log
- Each job keeps its own log in memory, next to the job: a start line, every phase change, image downloads (`downloading <image> (n of m)`, a note at each quarter, `Pulled <image> (<size>)`), every line `docker compose up` prints, rollback and clean-up steps, and `Done` or `Failed: <reason>`.
- When `docker compose up` fails, the job log also gets the last 20 lines each container of the app wrote (at most 120 in all, prefixed `[<service>]`), read before any rollback or clean-up removes the containers: Compose only says that a container is unhealthy or exited, the reason is in its own output.
- The `<reason>` of a failed `docker compose` run is taken from its last 20 error lines without the progress lines (`Container x  Healthy`), joined with `; `, so the actual error is not hidden behind a progress line. A job interrupted by a shutdown ends with a line saying so.
- Lines have a sequence number, a time and a level (`info`, `warn`, `error`); compose lines that mention an error are `warn`, failures are `error`. Colour codes and control characters are removed.
- Bounds: at most 2,000 lines and 256 KiB per job, each line cut at 2 KiB with `…`; the oldest lines go first. The log is dropped with its job (the last 50 finished jobs are kept). Nothing is written to disk.
- Lines never contain environment values or secrets: they come from Docker's pull progress and compose's own status lines.
- Live lines go through their own broadcast feed, so a chatty compose never pushes job events out of the event stream. A follower that falls behind catches up from the kept log by sequence number; the stream ends with a `done` event once the job is final. Known limit: a follower that lagged past the job's end notices it at the next line or keep-alive.

### Container logs
The Apps window shows each app's container logs live, with severity and service filters, search
with highlighted matches and next and previous controls, and pause and resume. ANSI control
sequences are removed in the viewer. Consecutive identical lines from the same service share a
row with a count. Copy uses plain text and includes each occurrence in the current filtered
view; individual rows can be copied too. Download asks the server for the recent output of the
chosen service, or of all of them, so it is not limited to the lines on screen (API below).

### Opening from any address
"Open" (the app's page, its context menu, the store's Open button) never uses a stored server address. The host is always the one the browser is using now (`location.hostname`), so an app opens on the LAN IP, `<hostname>.local`, the Tailscale IP, the MagicDNS name or any other name the UI was reached through. Same decision and reasoning as for link shortcuts ([`links.md`](links.md#opening-from-any-address)): IP or name both work; over Tailscale the MagicDNS name is the stable one.
- **Directly**: `<scheme>://<current host>:<webPort><webPath>`, where the scheme is the one the app's catalog entry gives (`http` unless the app serves HTTPS itself). The page's own scheme is never copied: LarOS's certificates cover only LarOS and the gateway, so copying `https:` would break apps that serve plain HTTP on their port. The tailnet reaches every port, so this also works over Tailscale.
- **Through the Cloudflare tunnel**: Open uses the public HTTPS name returned by LarOS. An explicit publication wins over [an automatic app address](app-addresses.md). An app with no public name explains how to make it available instead of opening its local port. LAN and Tailscale still use the app's own scheme and port.
- The UI reads the gateway lists only when the page's host is neither an IP nor one of the server's own names, so on the LAN and the tailnet opening an app costs a single request per session (`GET /api/v1/system/addresses`).
- Tailscale exposures (`https://<MagicDNS name>:<port>`) are not chosen automatically: on the tailnet the app's own port already answers.
- The rule is `appOpenUrl` in `web/src/lib/serverUrl/`, with tests.

## API
| Route | What it does |
|---|---|
| `GET /api/v1/apps` | Installed apps with state, `presence`, `progress` (of the running job, else `null`) and containers (`name` and `icon` are the user's when set, with `customName` and `customIcon`; `webScheme` is `http` or `https`), plus `otherContainers` and `dockerAvailable` |
| `POST /api/v1/apps/{id}/start` · `stop` · `restart` | Acts on all the app's containers; 204 |
| `GET /api/v1/apps/{id}/logs?tail=200` | Last lines as JSON; with `follow=true`, SSE with one `log` event per line |
| `GET /api/v1/apps/{id}/logs/download?service=&tail=10000` | Plain-text attachment `<id>-logs-<YYYYMMDDTHHMMSSZ>.txt`, one `service \| line` per line, streamed; `tail` is capped at 100,000 |
| `GET /api/v1/apps/{id}/stats` | CPU, memory and `network` (`{ rxBytes, txBytes }` or `null`), summed and per container (takes about 1 s) |
| `GET /api/v1/apps/usage` | `[{ id, usage }]`: the same as `stats` for every installed app at once, read in parallel (about 1 s in all); a stopped app has no containers and reads 0; 503 `unavailable` when Docker is down and an app is installed |
| `GET /api/v1/apps/plan?storeId=` | `InstallPreviewDto`: `supported`, `installed`, `permissions` (with `elevated`), `ports` (`port`, `target`, `protocol`, `hostPort`, `inUse`, `suggestion`), `webPort`, `notes` (`{ en, ptBr }` or `null`), `env` (`services`, `name`, `value`, `need`: `set`/`missing`/`generated`, `description`) |
| `POST /api/v1/apps/install` | `{ storeId, ports?: { "8080": 8090 }, approved?: PermissionsDto, env?: { service, name, value }[] }` → 202 `{ jobId, appId }`; 409 `app_permissions_unapproved` when the app is elevated and `approved` does not cover it |
| `POST /api/v1/apps/custom/convert` | `{ kind: "compose", compose }` · `{ kind: "url", url }` · `{ kind: "dockerRun", command }` · `{ kind: "form", form }` → `{ compose, warnings, preview: InstallPreviewDto }`; 400 `invalid` with the reason, 503 `unavailable` when a link cannot be downloaded |
| `POST /api/v1/apps/custom` | `{ id, name, icon?, webPort?, webPath?, compose, approved? }` → 202 `{ jobId, appId }`; 409 `app_permissions_unapproved` as for `install` |
| `GET /api/v1/apps/{id}/settings` | `{ autoUpdate, restart ("file" for the app's own), memoryMib (null for the app's own), readOnly, network ("default", "host", "shared"), gpu ("none", "auto"), imagePolicy ("follow", "pinned"), imageTags ([{ service, tag }]), fileServices, binds, displayName, iconUrl, ports, env, volumes, labels, services, filePorts, notes }`; `ports` and `filePorts` are `{ service, containerPort, protocol ("tcp", "udp"), hostPort }`, `env` `{ service, name, value }`, `volumes` `{ service, hostPath, containerPath, readOnly }`, `labels` `{ service, key, value }` |
| `GET /api/v1/apps/{id}/compose` | `{ yaml, edited }` |
| `POST /api/v1/apps/{id}/compose/check` | `{ yaml }` → `{ errors: { error, code, params }[], permissions }` (each problem shaped like an error body); changes nothing |
| `PUT /api/v1/apps/{id}/compose` | `{ yaml }` → 202 `{ jobId, appId }` (`reconfigure` with rollback); 400 `invalid` or 409 `conflict` when the check fails |
| `DELETE /api/v1/apps/{id}/compose` | Back to the file the app came with → 202 `{ jobId, appId }`; 400 `invalid` when it was never edited |
| `GET /api/v1/apps/{id}/versions` | `{ pinned, services: ServiceImageDto[] }`: per service `image`, `tag`, `moving`, `pinned`, `currentVersion`, `currentDigest`, `builtAt`, and from the last check `kind` (`"version"`, `"newBuild"` or `null`), `availableVersion`, `availableDigest` |
| `GET /api/v1/apps/gpu` | `{ renderNodes, videoDevices, groups, nvidia, available }` |
| `PATCH /api/v1/apps/{id}/settings` | Only the fields to change (`memoryMib: 0` removes the limit, `displayName: null` and `iconUrl: null` go back to the app's own, each list replaces the whole list) → `{ settings, job }`, where `job` is the `reconfigure` ticket or `null` when only `autoUpdate`, the name or the icon changed |
| `POST /api/v1/apps/{id}/update` · `rollback` | 202 `{ jobId, appId }`; `update` takes an optional `{ approved?: PermissionsDto }` and answers 409 `app_permissions_unapproved` when the update needs approval without it |
| `POST /api/v1/apps/{id}/repair-permissions` | Creates the app's missing data folders and hands root-owned entries in them to the app's user → `{ created, fixed }` |
| `DELETE /api/v1/apps/{id}?deleteData=true` | 202 `{ jobId, appId }` |
| `GET /api/v1/apps/jobs` | Running and recent jobs, newest first; each with `appName` and `appIcon` |
| `GET /api/v1/apps/jobs/{id}/log` | `{ job, lines: { seq, at, level, text }[] }`; 404 for an unknown job, 400 for a bad id |
| `GET /api/v1/apps/jobs/{id}/log/stream` | SSE: the kept lines, then live ones, as `line` events; a final `done` event carries the job (or `null` when it is gone) |
| `GET /api/v1/apps/presence` | `{ dockerAvailable, apps: { appId, appName, appIcon, presence, ghost, progress, jobId, jobKind, jobPhase }[] }`: installed apps, then ghosts |
| `GET /api/v1/apps/updates` | Apps with an update, from the last daily check: `appId`, `currentVersion`, `storeVersion`, `newerImages`, `services` (as in `/versions`), `permissions` of the updated file and `approvalRequired` |
| `GET /api/v1/apps/events` | SSE: `job`, `app` and `presence` events, with keep-alive |

## Edge cases
- Docker missing or stopped: the server still starts; the list shows apps as `unknown` with `dockerAvailable: false`; actions answer 503 `unavailable`.
- App recorded without containers (removed by hand): state `missing`; start answers 404.
- Update to an image that does not exist: the pull fails, the app goes back by itself and keeps running (covered by an end-to-end test on real Docker: `cargo test -p lar-server --test apps_docker -- --ignored`, as root).
- Known limits: `--wait` treats a one-shot container that exits as a failure; rollback does not undo database migrations an app ran; the version shown after a rollback comes from the main image tag; removing an app leaves its `lar-rollback/...:prev` tag behind (no extra disk, the layers are shared).
- A `lar-*` project without a record (left over from an interrupted removal): shown under "other containers", so nothing stays hidden.

## Slices
- **Slice 1 (done)**: domain, SQLite record, Docker adapter, list, start/stop/restart, logs and usage. The `CustomApp` and `AppSource` types are already defined for the migration work.
- **Slice 2 (done)**: store catalog (see `store.md`).
- **Slice 3 (done)**: install (from the store, from a custom compose, imported), update with rollback, remove, permissions, port conflicts, SSE event stream, daily update check, Docker events.
- **Slice 4 (done)**: Store and Apps screens in the UI.
- **Slice 5a**: custom apps from a link, a `docker run` command or a form, with a review step.
- **Slice 5b**: per-app settings (automatic updates, restart, memory, read-only folders, network) with a `reconfigure` job.
- **Slice 5c**: GPU for apps (render nodes, Raspberry Pi V4L2 codecs, NVIDIA).
- **Slice 5d**: advanced settings (name, icon, ports, environment, folders, labels) and the compose editor.
- **Slice 5e**: app presence (desktop badges and ghost icons), job logs watched live, container log search and download.
