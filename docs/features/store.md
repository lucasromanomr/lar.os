# Store

## Goal
Install and manage Docker apps with one click, from a large and maintained catalog, without depending on another system.

## LarOS selection
LarOS includes a [selection of apps and guides](store-selection.md) in each release. The selection is immediately available offline. Installation still needs Docker and access to the image registry. These apps use the same search, platform filters, install plan, permission checks and update workflow as other Store apps.

The read-only source `laros.local` is built into the server. Its id contains a dot, which a downloadable source id cannot contain. Its apps use `laros--<slug>`, with a double dash that neither a normalized catalog folder nor an added store prefix can produce. The five editorial picks appear first in Featured in editorial order. The selection stays out of Recently updated. Lists and category counts include the compatible apps from every source.

The server joins the selection in memory after reading or saving the downloaded catalog. Neither the database nor the disk cache stores the selection. An upgrade therefore takes effect even with a cache from an older version, no internet connection or an unchanged archive. A missing joined cache can be rebuilt from the saved per-source copies.

## Downloadable catalog
- The default community catalog downloads a release archive of Compose files and lists. Override its address with `LAR_STORE_URL`. See [Credits](../../CREDITS.md) for the catalog origin and license.
- Why not the `.tar.gz` of the `main` branch: it carries every image in the repository and is over 250 MB. It is still accepted: any `.zip` or `.tar.gz` in the Compose layout works (the format is detected from the first bytes), including a branch zip of another store with the same layout.
- From the archive LarOS reads only `.../Apps/<Folder>/docker-compose.yml` (or `.yaml`) and, outside `Apps/`, `category-list.json`, `featured-apps.json` and `recommend-list.json` (the one closest to the root if there are several). Everything else is ignored.
- Downloadable catalogs supply their own links to icons and screenshots. See `CREDITS.md` for attribution.

## LarOS's own app format (`StoreApp`)
| Field | Where it comes from |
|---|---|
| `id` | Folder name under `Apps/`, normalized to `[a-z0-9-]` (up to 63 characters; `Node-RED` becomes `node-red`, `llama.cpp` becomes `llama-cpp`). It is the same name the featured lists use, and it serves as Compose project name and URL segment. |
| `sourceAppId` | Original catalog identifier used to recognize apps during migration. |
| `storeId` | The app's source, either `laros.local` or a downloadable catalog id. |
| `name` | English `title`; without a title, the folder name. |
| `tagline`, `description`, `releaseNotes` | Text per language. English: `en_US`, then `en_GB`, then any language present. Portuguese: `pt_BR`, then `pt_PT`. Plain text (no languages) counts as English. The API picks by `lang` and falls back to English. |
| `notes` | `tips.before_install`: default sign-in details and first steps, per language as above. A few files put the per-language text straight under `tips`; that counts too. Plain text where `` `x` `` marks a value to copy; never rendered as HTML. Empty when missing. |
| `category`, `developer`, `author`, `icon`, `thumbnail` | Same-named fields in the catalog metadata (empty when missing). |
| `screenshots` | `screenshot_link` (or `screenshot`). |
| `architectures` | `architectures`, lowercased. An empty list means "runs on any". |
| `mainService` | the main service declared in the metadata; if missing: the only service, the one publishing the web port, or the first in alphabetical order. A `main` that is not in `services` invalidates the app. |
| `webPort` | `port_map` when it is a number; otherwise the main service's first published port, in long form (`published: "8097"`) or short form (`"8080:80"`, `"127.0.0.1:8080:80/tcp"`). Ranges (`"9000-9010:..."`) and container-only ports do not count. With none (for example `network_mode: host` without `port_map`), it stays empty. |
| `webPath` | `index` with exactly one leading `/` (`panel`, `/panel` and `//panel` all give `/panel`); default `/`. |
| `webScheme` | `scheme`: `https` (any case) for apps whose page only answers HTTPS, such as Crafty; anything else, or no field, is `http`. |
| `version` | the version in the metadata; otherwise the main service's image tag; otherwise `latest`. |
| `updatedAt` | `update_at`, as the catalog wrote it (usually `YYYY-MM-DD`). |
| `compose` | The file's original text, unchanged. Installation starts from it. |

Rules for the catalog as a whole:
- Apps with the same `id` (two folders that normalize alike): the first one wins.
- Apps are sorted by name, ignoring case and accents.
- Featured and recommended entries pointing to a missing app are dropped.
- Categories follow the order of `category-list.json` (the `font` field becomes the icon); categories used by apps but missing from the list go last, without an icon; categories with no app are not shown.
- YAML is read with `serde-saphyr` (anchors and `<<` accepted; duplicate keys rejected, as Docker Compose itself does).

## Sources
Downloadable sources live in the `store_sources` table.
- The **community** catalog at `LAR_STORE_URL` supplies the community picks in Featured and Recommended. Its apps keep their plain ids (`jellyfin`). Users can turn it off and back on.
- **Outside** sources use an HTTPS address for a `.zip` or `.tar.gz` catalog. LarOS detects the format from the archive and stores it for future refreshes. The source link stays available for inspection before adding a catalog.
- Each source gets a short id from its name (`Big Bear` → `bigbear`, `bigbear2` when taken; `[a-z0-9]`, at most 16). Its apps are listed as `<source>-<app>` (`bigbear-jellyfin`), so two stores never fight over a name and an installed app always points back to the copy it came from. Apps whose prefixed id would pass 63 characters are left out.
- Every app says its source in `storeId`. Outside apps go through the same install checks as any other, including the approval of host-level power.
- A downloadable source can be turned off (its apps leave the store, its saved catalog stays) or, when it is an outside one, removed (its saved catalog is deleted too). Apps already installed from it keep running; they no longer find newer versions in the store.
- Each downloaded catalog is saved in `<LAR_DATA_DIR>/store/sources/<id>/catalog.json`. The combined download cache lives in `<LAR_DATA_DIR>/store/catalog.json`.

## YAML manifest catalogs
A manifest-based catalog has one directory per app with a YAML manifest and `docker-compose.yml`. Add the branch archive of the catalog repository.
- From the manifest: `id` (the app id, before the source prefix), `name`, `tagline`, `description`, `releaseNotes`, `category` (first letter upper-cased), `version`, `developer`, `submitter` (shown as who packaged it), `icon` and `gallery` (only absolute `https://` links; the original source names gallery files relative to a host LarOS does not guess), `path` (the page path) and `defaultUsername`/`defaultPassword` (shown as the install notes). The manifest lists no architectures, so these apps count as running anywhere.
- The source serves every app through its own `app_proxy` service, whose `APP_HOST` (`<app-id>_<service>_1`) and `APP_PORT` say where the page is. LarOS drops that service and publishes the page itself: the named service gets `<port>:<APP_PORT>`, where `<port>` is the manifest's `port`, unless it already publishes `APP_PORT` or uses host networking. Container names of the app's own services (`<app-id>_<service>_1`) in values become plain service names, and `hostname`/`container_name` are dropped.
- Folders: `${APP_DATA_DIR}` becomes `/DATA/AppData/$AppID`. Shared storage resolves to `/DATA` and follows the configured Files root.
- Left out of the store (with an info log), because LarOS cannot give them what they expect from the source: apps with `dependencies` on other catalog apps, `torOnly` apps, apps whose password comes from a private seed (`deterministicPassword`), and apps whose compose uses any other variable without a default (`APP_PASSWORD`, `APP_SEED`, `DEVICE_DOMAIN_NAME`, `APP_BITCOIN_*`, Tor addresses...) or a source-specific folder. `$AppID`, `$PUID`, `$PGID` and `$TZ` are kept for the install to fill.
- A store with no app left counts as unreadable, like an archive with no valid Compose app.

## JSON catalogs
A JSON catalog keeps each app in `apps/<id>/`: `config.json` (the app's facts), `docker-compose.json` (the "dynamic compose": schema version 2, a list of services in catalog-specific fields) and `metadata/description.md` and `metadata/logo.jpg`. Apps with only the older `docker-compose.yml` are skipped; they depend on a source-specific reverse proxy and networks.
- From `config.json`: `id`, `name`, `short_desc` (tagline), `description` (replaced by `description.md` when present), the first of `categories` (first letter upper-cased), `author` (shown as the developer), `version`, `supported_architectures`, `updated_at` (milliseconds, shown as `YYYY-MM-DD`), `port` (the page's host port), `url_suffix` (page path) and `https`. Apps with `available: false` or `deprecated: true` are skipped.
- The icon is `metadata/logo.jpg` linked on `raw.githubusercontent.com` when the source is a GitHub branch download (`https://github.com/<owner>/<repo>/archive/refs/heads/<branch>.zip`); other sources show the default icon.
- Each service becomes a Compose service: `addPorts` become `host:container` entries (`/udp` too when `udp` is set), `volumes` become `hostPath:containerPath[:ro]`, `environment` key/value pairs a map, and the other fields take their Compose names (`workingDir` → `working_dir`, `extraLabels` → `labels`, `healthCheck` → `healthcheck`, `dependsOn` → `depends_on`...). The `isMain` service gets `<port>:<internalPort>` and serves the page.
- Variables: `${APP_DATA_DIR}` becomes `/DATA/AppData/$AppID`, `${ROOT_FOLDER_HOST}/media` becomes `/DATA/Media`, `${APP_PORT}` the app's port, `${NETWORK_INTERFACE}` `0.0.0.0`, and `${APP_DOMAIN}` `localhost:<port>` (LarOS gives apps no domain of their own). An environment value that is exactly `${APP_DOMAIN}` or one of the app's `form_fields` variables becomes blank (or the field's `default`), so the install dialog asks for it; generated secrets follow the usual rule of `apps.md`.
- Left out: apps with per-processor `overrides`, apps using a form variable inside a longer value, any other variable without a default, or a source-specific folder.

## Catalog refresh
- At start, a background task loads the disk cache (`<LAR_DATA_DIR>/store/catalog.json`) and then asks every enabled source for its catalog, one after the other; after that it repeats every 24 h. It stops when the server shuts down.
- A source that fails keeps the catalog it had and is reported in `failed`; the refresh is an error only when every enabled source fails. When any source changed, the store's catalog is joined again; turning a source on or off, adding or removing one joins it again without downloading.
- The request carries `If-None-Match` with the stored catalog's ETag; a `304` answer means "nothing changed" and nothing is downloaded or converted.
- The download streams into an unnamed temporary file in `<LAR_DATA_DIR>/store/` (it disappears on its own), never fully in memory, with a 512 MB limit; conversion runs on a blocking thread.
- Limits against hostile archives: at most 1 MiB per `docker-compose.yml`, manifest or list (bigger ones are skipped with a log warning), 2 GiB uncompressed for `.tar.gz`, at most 10,000 kept files and 64 MiB of kept text for the whole archive (past either, the whole read fails and the last good catalog stays), 20 s to connect, 60 s without data and 15 min in total.
- Invalid compose: the app is skipped and logged; the rest of the catalog goes on. An archive without any valid app (error page, wrong URL) counts as a failure.
- A network or conversion failure never deletes or replaces the cache: the store keeps the last good catalog, and `POST /api/v1/store/refresh` answers with an error.
- The cache is written atomically (temporary file and `rename`), one write at a time, and kept in memory. When read, each app goes through the domain rules again; an unreadable cache, an old format or a cache with no valid app is treated as missing (with a log warning) and downloaded again.
- Refreshes run one at a time: a manual refresh that arrives during the scheduled one waits for it, so two downloads never race to write the cache.
- The store lists only apps for the server's architecture (`arm64` on the Pi); an app's detail by `id` works for any of them.

## API
All routes require a session. `lang` accepts `pt-BR` (default) or `en`; any other value gives `400`.

| Route | What it returns |
|---|---|
| `GET /api/v1/store?lang=` | Store home: featured, recommended, `recentlyUpdated` (the 12 apps for this server the catalogs changed last, newest first; apps without a date are left out), categories with counts, app total and `fetchedAt` (`null` when no downloaded apps are available). |
| `GET /api/v1/store/apps?category=&q=&arch=&sort=&lang=` | Light list (no description or compose), by name. `category` ignores case; `q` searches name, tagline (English and Portuguese) and developer, ignoring case and accents. `arch=all` also lists apps made for other processors (`arch=here`, the default, only this server's); `sort=updated` puts the most recently changed apps first (by `updatedAt`, apps without a date last, ties by name; `sort=name` is the default). `source=<id>` keeps one source's apps; `access=none` leaves out apps that ask for system access. Each entry says `runsHere` and `systemAccess` (installing it grants host network or processes, privileged mode, Docker, devices, extra capabilities, unconfined security options or folders outside the user's files: the same rules as the install sheet's permissions, read from the Compose file once per catalog). Other values give `400`. |
| `GET /api/v1/store/apps/{id}?lang=` | Everything about one app, with description, release notes, screenshots, the original compose and `runsHere`. `404` if it does not exist; `400` if the `id` is invalid. |
| `GET /api/v1/store/categories` | Categories with the number of apps for this server. |
| `POST /api/v1/store/refresh` | Refreshes now. Answers `changed`, `appCount`, `fetchedAt` and `failed` (ids of sources that could not be read). |
| `GET /api/v1/store/sources` | Each entry has `id`, `name`, `url`, `kind`, `enabled`, `builtin` and `appCount`. The first is LarOS, always enabled with `kind: "bundled"` and an empty URL. Only downloadable source ids are valid for PATCH and DELETE. |
| `POST /api/v1/store/sources` | `{ name, url }`: reads the store and adds it (`201`). Errors: `store_source_name_invalid`, `store_source_url_invalid` (400), `store_source_exists` (409), `store_source_unreachable` (400). |
| `PATCH /api/v1/store/sources/{id}` | `{ enabled }`: turns a source on or off (`204`). |
| `DELETE /api/v1/store/sources/{id}` | Removes an outside source (`204`); `store_source_builtin` (409) for the built-in one. |

## Browsing
- The sidebar (on a phone, the chip row on Discover) has Discover, **All apps**, **Installed** and **Updates**, then the categories. Installed and Updates show how many apps they hold.
- Installed lists the store apps that are installed here, Updates the installed store apps with something newer waiting (the daily update check of `apps.md`, `GET /api/v1/apps/updates`). Both are filtered in the browser from the full list.
- Discover shows, after Recommended, a **Recently updated** shelf (`recentlyUpdated` of the home).
- An app's page ends with **Similar apps**: up to six other apps of the same category that run here, the built-in store's first. Nothing shows while they load or when there are none.
- Every list has the same options on top, kept while moving between lists: order by **Name** or **Recently updated**, the **store** (a menu with "All stores" and each source that is on, always shown so users find it), a **Filters** menu (all stores / LarOS picks only / other stores only, hide apps that ask for system access, hide installed apps, clear filters, and Manage stores… to the Sources page; its button counts the filters that are on and a list emptied by them offers Clear filters), and **Other processors**, which also lists apps made for another architecture. Those cannot be installed: their button reads "Not for this server" and is disabled. Apps that ask for system access carry an orange shield next to their name, and the app page's Information block has a System access line.
- **Sources** shows the read-only LarOS selection and its app count first. Each downloadable source has an app count and host, an on/off switch, a badge for YAML and JSON catalogs, and, for added stores, Remove (with a confirmation that says installed apps keep running). Below, **Add a store** asks for a name and an `https://` address; while the server reads the store the dialog says so, and a refusal is worded from its error code. Below, **Well-known stores** lists optional catalogs by purpose or format with their format; none is added until the user adds it. Opening one shows a sheet with what it is, who keeps it, its format, rough size, site, address and what to know (such as which apps are left out), and **Add**; one already among the sources says so instead. Any change reloads the open list.
- An app from an added store shows a "Third party" badge next to its developer, and its page lists the source by name.
- The sidebar can be collapsed; the choice is remembered on the device (`useSidebarOpen("store")`).
- The main button of an app reads, in order: the progress of a running job, **Update** when an update waits (an update that asks for new permissions opens the app's page, where they are reviewed), **Open** once installed, **Install** otherwise.

## Installing (slice 3, see `apps.md`)
1. Reject apps without the server's architecture (`arm64` on the Pi).
2. Replace compose variables: `$AppID`, `$PUID`, `$PGID` (default 1000), `$TZ` (server time zone). A `TZ` a service declares empty (`TZ:` or `- TZ=`, as FreshRSS does) also gets the server time zone.
3. Replace `/DATA/AppData/` with the apps' data root (`<LAR_FILES_ROOT>/AppData/`).
4. Check published ports against existing containers and listening sockets; suggest a free port.
5. Before installing, the dialog shows the app's `notes` (with a copy button) and its environment variables with the catalog's values and catalog variable descriptions. Variables that are blank or name a variable nothing defines (`$MYJDOWNLOADER_EMAIL`, `${OPENAI_ACCESS_TOKEN}`) are marked missing and listed first; they do not block the install, since several are optional. See "Variables at install" in `apps.md`.
6. Refuse host-level power (privileged mode, host namespaces, capabilities, devices, unconfined security options, the Docker socket, system folders) unless the user approved exactly those permissions; see "Approving host-level power" in `apps.md`.
7. Before queuing the install, check the rendered services' images against the server platform (`linux/arm64` or `linux/amd64`) using Docker's registry metadata. A mismatch in a service's requested platform or in an image's reported platforms returns `app_image_platform_unsupported`, with the image and required platform. If registry metadata is unavailable, Docker can still pull the image. LarOS inspects the downloaded images before starting the containers.
8. Write `<LAR_DATA_DIR>/apps/<id>/docker-compose.yml` and bring the `lar-<id>` project up (separate arguments, never a shell).
9. Progress tracked per job: pulling images, starting, ready or error, streamed over SSE.

## Catalog audit
`crates/infrastructure/src/store/catalog_audit_tests.rs` runs a whole extracted catalog through the real converter and renderer (`LAR_AUDIT_CATALOG=<Apps/> cargo test -p lar-infrastructure catalog_audit -- --ignored --nocapture`). It checks that every app converts and renders, lists apps without a web port, web ports no service publishes, variables nothing defines, variables the user should fill in, file-looking bind sources (`/etc/resolv.conf`, `/var/run/docker.sock`) and fails if LarOS would create one of those as a folder. On the December 2026 catalog: 182 apps, all converted and rendered; 63 with notes; 5 without a web port (DuckDNS, NetBird, RoonServer, Twingate, playit-agent: none has a web page); 4 with undefined variables (JDownloader2, Maybe, Sure, Twingate); 15 with variables to fill in; 13 file binds, none created by LarOS.

`crates/server/tests/store_catalog_docker.rs` installs popular apps from the real catalog zip on the real Docker daemon and checks each runs without restarts and answers HTTP (`LAR_SMOKE_CATALOG_ZIP=main.zip cargo test -p lar-server --test store_catalog_docker -- --ignored --nocapture`, as root).

## Edge cases
- Docker missing or stopped: the store still shows the catalog and explains that Docker must be installed; action endpoints answer `Unavailable`.
- Without network access the Store keeps the last downloaded catalog. The LarOS selection remains available even with an empty cache and `fetchedAt: null`.
- Invalid compose: the app is skipped in the catalog and logged.
