# Docker space

## Goal
Apps pile up leftovers on a small server: old image versions after updates, containers that stopped long ago, volumes nobody mounts any more and build cache from custom images. On a Raspberry Pi with one SSD this fills the disk without anyone noticing. The Docker page in System Settings shows how much space Docker holds, what can be given back safely, and removes it after the owner has seen the exact list.

## Behaviour
- **Overview**: four categories, each with its size and what can be reclaimed: images, stopped containers, volumes and build cache. A stacked bar shows the share of each category; a meter per category shows the reclaimable part.
- **Choose**: a switch per category. Images, stopped containers and build cache start on; volumes start off, because a volume can hold data.
- **Review**: asks the server for a preview. It lists, by category, every item that would be removed (name, tag or id, size) and every item that stays, with the reason it stays. Nothing is removed yet.
- **Confirm**: a destructive dialog repeats the total and the count. Confirming removes exactly what the categories allow at that moment, and the page shows what was removed, what failed, and the space freed.
- **Weekly cleanup**: an optional switch (off by default) removes unused images once a week, in the background, with the same rules. Nothing else is cleaned automatically.

## Rules (server)
The rules live in the domain and decide every removal, whether in the preview, the cleanup, or the weekly job. When a rule cannot tell whether something is safe, the item stays and the preview says why.

**Containers** (only those that are exited, created or dead; running, paused and restarting containers are never touched):
- A container of an installed LarOS app (Compose project `lar-<id>` of an app in the apps list) stays.
- A container of the old system stays: a container parked by the migration (name with the parking marker), or one whose name, project or labels mention Home io, CasaOS, ZimaOS or umbrel.

**Images** (an image is removed only when nothing below keeps it):
- Used by any container that stays, running or stopped. Containers removed in the same cleanup do not count, so an image freed by them goes too.
- Named by an installed app: the image references of its current, original and previous Compose files and its pinned digests. Names are compared after Docker Hub normalisation (`nginx` = `docker.io/library/nginx:latest`), digests by value.
- Tagged `lar-rollback/…`: the previous version kept for a rollback after an update.
- A tag that mentions Home io, CasaOS, ZimaOS or umbrel.
- An image with several tags is removed tag by tag without force, so Docker itself refuses a tag still in use.

**Volumes** (the most careful category):
- Mounted by any container that stays: kept.
- Name or labels mentioning Home io, CasaOS, ZimaOS or umbrel, or belonging to a Compose project of the old system: kept.
- Belonging to an installed app's project: kept.
- Belonging to a Compose project that still has containers: kept.
- Anonymous volumes and volumes without labels, with no container: removed.
- Volumes of a Compose project with no container left (the project is gone): removed.
- Any other label (another tool made it): kept, reason "unknown owner".

**Build cache**: every entry not in use is removed (Docker's `builder prune --all`).

Other rules:
- A request with no category is refused (`400`, code `docker_cleanup_empty`).
- One cleanup at a time; a second one answers `409`, code `docker_cleanup_running`.
- A failed removal (Docker refuses, the item vanished) is reported and the cleanup goes on with the rest.
- Every cleanup is logged at INFO: what, how many, how many bytes.
- Trial mode refuses the cleanup and the weekly switch, and the weekly job does not run, because Docker is shared with Home io there.

## API
| Method | Path | Answer |
|---|---|---|
| `GET` | `/api/v1/docker/space` | Usage per category, with what is reclaimable under the rules |
| `POST` | `/api/v1/docker/space/preview` | The plan: items to remove, kept items with reasons, total |
| `POST` | `/api/v1/docker/space/clean` | The report: removed items, failures, bytes freed |
| `GET` | `/api/v1/docker/space/auto` | `{ enabled, lastRunAt }` |
| `PUT` | `/api/v1/docker/space/auto` | Sets `{ enabled }`; answers the new state |

The preview and clean body is `{ images, volumes, buildCache, stoppedContainers }` (booleans). Everything needs a session. Docker not running answers `503 unavailable`.

## Edge cases
- The cleanup plans again from Docker's current state instead of trusting the preview, so something that started being used between preview and confirm is kept.
- Sizes are estimates: an image's size counts only the layers it does not share. Layers shared by two removed images are freed too, so the real gain can be larger.
- Volume and build cache sizes come from Docker's disk-usage report; older Docker versions that answer in the old format leave those sizes unknown, shown as zero, and the volumes are still judged by the rules above.
- The weekly job checks every hour whether a week has passed since its last run, so a server that was off on the day catches up when it comes back.
