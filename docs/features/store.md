# Store and apps

## Goal
Install and manage Docker apps with one click, from a large, maintained catalogue, without depending on another system.

## Catalogue source
- The official CasaOS/ZimaOS store (`IceWhaleTech/CasaOS-AppStore`, Apache-2.0, ~180 apps, updated in 2026) is the default source. Lar downloads the archive of the `main` branch (address configurable through `LAR_STORE_URL`), reads each `Apps/<Name>/docker-compose.yml` and converts it to its own format, cached on disk (`<LAR_DATA_DIR>/store/`).
- Other stores in the same format can be added later (a list of URLs).
- Credits in `CREDITS.md`; icons and screenshots come from the catalogue's own links and are not bundled.

## Lar's own app format (`StoreApp`)
`id` (the `x-casaos.id` or the directory name), `name`, `tagline` and `description` (preferring `pt_BR`, then `en_US`), `category`, `developer`, `icon`, `screenshots`, `architectures`, `mainService`, `webPort` (published port of the main service, `port_map` or the first port), `webPath` (`index`), `compose` (original text), `version` (tag of the main image).

## Installation
1. Reject apps that lack the server's architecture (`arm64` on the Pi).
2. Substitute compose variables: `$AppID`, `$PUID`, `$PGID` (default 1000), `$TZ` (the server's time zone), plus `$WEBUI_PORT` and similar ones when declared.
3. Replace `/DATA/AppData/` with the apps' data root (`<LAR_FILES_ROOT>/AppData/`).
4. Check published ports for conflicts with existing containers; suggest another free port.
5. Write to `<LAR_DATA_DIR>/apps/<id>/docker-compose.yml` and run `docker compose -p lar-<id> -f <file> up -d` (separate arguments, never a shell).
6. Progress tracked per task: pulling images, starting, ready or error, exposed over SSE.

## Management
- List of installed apps (`lar-*` projects) with state, CPU, memory and an open link (`http://<host>:<webPort>/<webPath>`).
- Start, stop, restart, view logs, update (`pull` + `up -d`), remove (with an option to delete data).
- Stray containers (outside Lar) appear in a separate section, with start/stop/logs only.

## Edge cases
- Docker missing or stopped: the Store shows the catalogue and explains that Docker must be installed; action endpoints answer `Unavailable`.
- Catalogue without network: uses the last cache; with no cache, an empty list with a warning.
- Invalid compose: the app is skipped in the catalogue and logged.
