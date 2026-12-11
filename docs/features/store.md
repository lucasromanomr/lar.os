# Store

## Goal
Install and manage Docker apps with one click, from a large and maintained catalog, without depending on another system.

## Catalog source
- The official CasaOS/ZimaOS store (`IceWhaleTech/CasaOS-AppStore`, Apache-2.0, ~180 apps) is the default source. LarOS downloads the store's **release zip** (`https://github.com/IceWhaleTech/CasaOS-AppStore/releases/latest/download/main.zip`, ~1.5 MB, only the `docker-compose.yml` files and the lists), configurable with `LAR_STORE_URL`.
- Why not the `.tar.gz` of the `main` branch: it carries every image in the repository and is over 250 MB. It is still accepted: any `.zip` or `.tar.gz` in the CasaOS layout works (the format is detected from the first bytes), including a branch zip of another store with the same layout.
- From the archive LarOS reads only `.../Apps/<Folder>/docker-compose.yml` (or `.yaml`) and, outside `Apps/`, `category-list.json`, `featured-apps.json` and `recommend-list.json` (the one closest to the root if there are several). Everything else is ignored.
- Credits in `CREDITS.md`; icons and screenshots come from the catalog's own links and are not bundled.

## LarOS's own app format (`StoreApp`)
| Field | Where it comes from |
|---|---|
| `id` | Folder name under `Apps/`, normalized to `[a-z0-9-]` (up to 63 characters; `Node-RED` becomes `node-red`, `llama.cpp` becomes `llama-cpp`). It is the same name the featured lists use, and it serves as Compose project name and URL segment. |
| `sourceAppId` | The original `x-casaos.id` (`org.icewhale.jellyfin`), kept to recognize apps installed by CasaOS during a migration. |
| `storeId` | The app's source (`casaos`). |
| `name` | English `title`; without a title, the folder name. |
| `tagline`, `description`, `releaseNotes` | Text per language. English: `en_US`, then `en_GB`, then any language present. Portuguese: `pt_BR`, then `pt_PT`. Plain text (no languages) counts as English. The API picks by `lang` and falls back to English. |
| `notes` | `tips.before_install`: default sign-in details and first steps (OpenList: user `admin`, password `casaos`), per language as above. A few files put the per-language text straight under `tips`; that counts too. Plain text where `` `x` `` marks a value to copy; never rendered as HTML. Empty when missing. |
| `category`, `developer`, `author`, `icon`, `thumbnail` | Same-named fields in `x-casaos` (empty when missing). |
| `screenshots` | `screenshot_link` (or `screenshot`). |
| `architectures` | `architectures`, lowercased. An empty list means "runs on any". |
| `mainService` | `x-casaos.main`; if missing: the only service, the one publishing the web port, or the first in alphabetical order. A `main` that is not in `services` invalidates the app. |
| `webPort` | `port_map` when it is a number; otherwise the main service's first published port, in long form (`published: "8097"`) or short form (`"8080:80"`, `"127.0.0.1:8080:80/tcp"`). Ranges (`"9000-9010:..."`) and container-only ports do not count. With none (for example `network_mode: host` without `port_map`), it stays empty. |
| `webPath` | `index` with exactly one leading `/` (`panel`, `/panel` and `//panel` all give `/panel`); default `/`. |
| `webScheme` | `scheme`: `https` (any case) for apps whose page only answers HTTPS, such as Crafty; anything else, or no field, is `http`. |
| `version` | `x-casaos.version`; otherwise the main service's image tag; otherwise `latest`. |
| `updatedAt` | `update_at`, as the catalog wrote it (usually `YYYY-MM-DD`). |
| `compose` | The file's original text, unchanged. Installation starts from it. |

Rules for the catalog as a whole:
- Apps with the same `id` (two folders that normalize alike): the first one wins.
- Apps are sorted by name, ignoring case and accents.
- Featured and recommended entries pointing to a missing app are dropped.
- Categories follow the order of `category-list.json` (the `font` field becomes the icon); categories used by apps but missing from the list go last, without an icon; categories with no app are not shown.
- YAML is read with `serde-saphyr` (anchors and `<<` accepted; duplicate keys rejected, as Docker Compose itself does).

## Catalog refresh
- At start, a background task loads the disk cache (`<LAR_DATA_DIR>/store/catalog.json`) and then asks the source for the catalog; after that it repeats every 24 h. It stops when the server shuts down.
- The request carries `If-None-Match` with the stored catalog's ETag; a `304` answer means "nothing changed" and nothing is downloaded or converted.
- The download streams into an unnamed temporary file in `<LAR_DATA_DIR>/store/` (it disappears on its own), never fully in memory, with a 512 MB limit; conversion runs on a blocking thread.
- Limits against hostile archives: at most 1 MiB per `docker-compose.yml` or list (bigger ones are skipped with a log warning), 2 GiB uncompressed for `.tar.gz`, at most 5,000 kept files and 64 MiB of kept text for the whole archive (past either, the whole read fails and the last good catalog stays), 20 s to connect, 60 s without data and 15 min in total.
- Invalid compose: the app is skipped and logged; the rest of the catalog goes on. An archive without any valid app (error page, wrong URL) counts as a failure.
- A network or conversion failure never deletes or replaces the cache: the store keeps the last good catalog, and `POST /api/v1/store/refresh` answers with an error.
- The cache is written atomically (temporary file and `rename`), one write at a time, and kept in memory. When read, each app goes through the domain rules again; an unreadable cache, an old format or a cache with no valid app is treated as missing (with a log warning) and downloaded again.
- Refreshes run one at a time: a manual refresh that arrives during the scheduled one waits for it, so two downloads never race to write the cache.
- The store lists only apps for the server's architecture (`arm64` on the Pi); an app's detail by `id` works for any of them.

## API
All routes require a session. `lang` accepts `pt-BR` (default) or `en`; any other value gives `400`.

| Route | What it returns |
|---|---|
| `GET /api/v1/store?lang=` | Store home: featured, recommended, categories with counts, app total and `fetchedAt` (`null` if there was never a catalog). |
| `GET /api/v1/store/apps?category=&q=&arch=&sort=&lang=` | Light list (no description or compose), by name. `category` ignores case; `q` searches name, tagline (English and Portuguese) and developer, ignoring case and accents. `arch=all` also lists apps made for other processors (`arch=here`, the default, only this server's); `sort=updated` puts the most recently changed apps first (by `updatedAt`, apps without a date last, ties by name; `sort=name` is the default). Each entry says `runsHere`. Other values give `400`. |
| `GET /api/v1/store/apps/{id}?lang=` | Everything about one app, with description, release notes, screenshots, the original compose and `runsHere`. `404` if it does not exist; `400` if the `id` is invalid. |
| `GET /api/v1/store/categories` | Categories with the number of apps for this server. |
| `POST /api/v1/store/refresh` | Refreshes now. Answers `changed`, `appCount` and `fetchedAt`. |

## Browsing
- The sidebar (on a phone, the chip row on Discover) has Discover, **All apps**, **Installed** and **Updates**, then the categories. Installed and Updates show how many apps they hold.
- Installed lists the store apps that are installed here, Updates the installed store apps with something newer waiting (the daily update check of `apps.md`, `GET /api/v1/apps/updates`). Both are filtered in the browser from the full list.
- Every list has the same options on top, kept while moving between lists: order by **Name** or **Recently updated**, and **Other processors**, which also lists apps made for another architecture. Those cannot be installed: their button reads "Not for this server" and is disabled.
- The main button of an app reads, in order: the progress of a running job, **Update** when an update waits (an update that asks for new permissions opens the app's page, where they are reviewed), **Open** once installed, **Get** otherwise.

## Installing (slice 3, see `apps.md`)
1. Reject apps without the server's architecture (`arm64` on the Pi).
2. Replace compose variables: `$AppID`, `$PUID`, `$PGID` (default 1000), `$TZ` (server time zone). A `TZ` a service declares empty (`TZ:` or `- TZ=`, as FreshRSS does) also gets the server time zone.
3. Replace `/DATA/AppData/` with the apps' data root (`<LAR_FILES_ROOT>/AppData/`).
4. Check published ports against existing containers and listening sockets; suggest a free port.
5. Before installing, the dialog shows the app's `notes` (with a copy button) and its environment variables with the catalog's values and `x-casaos.envs` descriptions. Variables that are blank or name a variable nothing defines (`$MYJDOWNLOADER_EMAIL`, `${OPENAI_ACCESS_TOKEN}`) are marked missing and listed first; they do not block the install, since several are optional. See "Variables at install" in `apps.md`.
6. Refuse host-level power (privileged mode, host namespaces, capabilities, devices, unconfined security options, the Docker socket, system folders) unless the user approved exactly those permissions; see "Approving host-level power" in `apps.md`.
7. Write `<LAR_DATA_DIR>/apps/<id>/docker-compose.yml` and bring the `lar-<id>` project up (separate arguments, never a shell).
8. Progress tracked per job: pulling images, starting, ready or error, streamed over SSE.

## Catalog audit
`crates/infrastructure/src/store/catalog_audit_tests.rs` runs a whole extracted catalog through the real converter and renderer (`LAR_AUDIT_CATALOG=<Apps/> cargo test -p lar-infrastructure catalog_audit -- --ignored --nocapture`). It checks that every app converts and renders, lists apps without a web port, web ports no service publishes, variables nothing defines, variables the user should fill in, file-looking bind sources (`/etc/resolv.conf`, `/var/run/docker.sock`) and fails if LarOS would create one of those as a folder. On the December 2026 catalog: 182 apps, all converted and rendered; 63 with notes; 5 without a web port (DuckDNS, NetBird, RoonServer, Twingate, playit-agent: none has a web page); 4 with undefined variables (JDownloader2, Maybe, Sure, Twingate); 15 with variables to fill in; 13 file binds, none created by LarOS.

`crates/server/tests/store_catalog_docker.rs` installs popular apps from the real catalog zip on the real Docker daemon and checks each runs without restarts and answers HTTP (`LAR_SMOKE_CATALOG_ZIP=main.zip cargo test -p lar-server --test store_catalog_docker -- --ignored --nocapture`, as root).

## Edge cases
- Docker missing or stopped: the store still shows the catalog and explains that Docker must be installed; action endpoints answer `Unavailable`.
- No network for the catalog: the last cache is used; with no cache, an empty list and `fetchedAt: null`, which the UI shows as a notice.
- Invalid compose: the app is skipped in the catalog and logged.
