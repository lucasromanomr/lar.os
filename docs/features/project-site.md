# Public project site

Cloudflare serves `site/` at `larosapp.lucasromano.me` as a Worker that has only
static files. Merging a change does not publish it. After a change in `site/`,
including Portuguese release notes, the owner publishes it from an up-to-date
checkout of `main`:

```sh
npx wrangler deploy --config site/wrangler.jsonc
```

Add `--dry-run` to check the configuration without publishing. `site/_headers`
sets the response headers, and `site/.assetsignore` lists the files that stay
out of the site.

Do not move `site/assets/icon.svg` or `site/assets/laros-logo.png`. The OAuth
client registration on Cloudflare points to a logo at a fixed address, shown on
the sign-in consent page. It currently uses `icon.svg`.

The home page presents LarOS and summarizes
the requirements from [the installation guide](../install.md). The blog announces
project changes, and the release notes page reads published releases from GitHub.
Keep references to other home server products in [Credits](../../CREDITS.md).
Describe installation choices, safety requirements and compatible data formats in
terms of what the user needs to do. Keep source addresses available for inspection
before the user connects a third-party catalog.

The site uses LarOS web design tokens for its light and dark themes and serves
Nunito and the original product screenshots locally. The home page shows the
stable install command. It describes automatic Docker setup on eligible new
servers and how to skip it. Beta always requires an explicit choice.

The requirements section has a copyable English and Brazilian Portuguese
prompt for an AI assistant. It asks the assistant to confirm the target server,
run the official read-only `get.sh --check --json` command, and explain
what is missing. It asks for approval before running the official installer and
tells the assistant to verify the service and address afterward. The prompt is
also available to read or copy manually.

After installing the web dependencies, run
`node --test scripts/check-site-install-prompt.mjs` to verify prompt copying in
both languages and the manual fallback.

The installation guide in the blog covers hardware, backup preparation and migration.

English is available without JavaScript. The site initially uses Brazilian
Portuguese when a preferred browser language starts with `pt`, and English
otherwise. The language switch applies across pages and remembers the explicit
choice when browser storage is available.

The release page lists live GitHub releases. It renders the original English
notes and uses the Portuguese notes in `site/releases.html` when a tag has a
translation. In Portuguese, other tags link to the original notes on GitHub.
The renderer accepts a small Markdown subset and HTTPS links. When GitHub
cannot be reached or rate-limits requests, readers can open the releases there.
