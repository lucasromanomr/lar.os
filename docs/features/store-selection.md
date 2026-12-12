# LarOS selection

The Store ships with a small editorial catalog for a home server. A person can compare real
screens, learn where the data lives and follow a short practical guide in English or Brazilian
Portuguese before committing to an installation. Opening Discover, a screenshot or an article
from this selection requires no external requests for its content. Installing uncached images
still needs access to the registry. External documentation opens only on request.

## Rules

- The LarOS shelf comes first on Discover. Preserve community shelves and user sources. Offer
  the same selection in the store filter. Always distinguish the publisher of an app from the
  source of its recipe. Use the reserved source identifier for editorial UI, never a display
  name or a matching app name. A third party might offer its own copy of any of these apps.
- Deliver screenshots, small icons, bilingual introductions, installation caveats and original
  articles with the product. Do not take HTML, articles, image paths or documentation targets
  for this section from a remote catalog. Preview images open at a readable size with a
  keyboard and touch. When an image fails, keep the article and installation usable.
- Prefer useful, actively maintained apps with upstream images on Linux amd64 and arm64,
  one web service, no host privileges and no shared default password. Keep the launch
  action, port conflicts, architecture checks, background installation, progress,
  installed state and updates on the same code paths as other apps.
- Only publish the web port. Persistent apps use separate folders under AppData. Describe
  first-account ownership, browser storage, exports and backup limitations explicitly.
  Keep initial setup on a trusted network. Do not claim external collaboration, remote
  access, TLS or application-level backups are included.
- To add an app, check the publisher's installation instructions, runtime, image manifest and
  license. Exercise initial setup with disposable data. Update the recipe, local assets,
  credits, both translations and their tests together. Refresh the selection with LarOS
  releases. Existing installations keep their saved settings.

## More apps by category

The selection also offers a searchable reference directory. Keep these projects separate from
the installation recipes. Each entry links to the project's own guide, the release reviewed
and the current release page. Display the review date. A project appearing here never creates
an install action or enables a third-party source. No browser or server makes background
requests to project websites. The release snapshot is refreshed by maintainers, excluding
drafts, prereleases and experimental tags, and checked into the repository for offline use.

## Maintenance

- Installation metadata lives in `crates/infrastructure/src/store/selection.yaml`. The
  two strings for each field in `web/src/i18n/store-selection.json` are English followed by
  Brazilian Portuguese. The server embeds them at compile time. A recipe change needs a
  server release. Screenshots and icons are in `web/public/images/store`. The guide keys
  live in the standard UI translations. A web update alone cannot add installable packages.
- Check the current stable tags and publication dates of directory projects with
  `python3 scripts/refresh-store-directory.py` from a checkout with GitHub CLI access.
  It writes a local snapshot only after every lookup succeeds. Review the diff, including
  repository transfers and upstreams with multiple release tracks. The version badge
  points to the reviewed release. The latest link follows the publisher's current choice.
  Directory versions do not override images in installation recipes or installed apps.
- `scripts/ci.sh docker` plans the selection without downloading the app images.
  The browser suite checks the layout and guide on three display sizes. Before changing
  any recipe, also install and remove it on a disposable server and check the HTTP endpoint.
