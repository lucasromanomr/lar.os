# Public project site

GitHub Pages serves `site/` directly. The home page presents LarOS and summarizes
the requirements from [the installation guide](../install.md). The blog announces
project changes, and the release notes page reads published releases from GitHub.

The site uses LarOS web design tokens for its light and dark themes and serves
Nunito and the original product screenshots locally. The home page shows the
Beta install command while the project is in public beta.

The blog's alternatives comparison cites first-party documentation, app
catalogs and release records. Its source access date identifies the snapshot.

English is available without JavaScript. The site initially uses Brazilian
Portuguese when a preferred browser language starts with `pt`, and English
otherwise. The language switch applies across pages and remembers the explicit
choice when browser storage is available.

The release page lists live GitHub releases. It renders the original English
notes and uses the Portuguese notes in `site/releases.html` when a tag has a
translation. In Portuguese, other tags link to the original notes on GitHub.
The renderer accepts a small Markdown subset and HTTPS links. When GitHub
cannot be reached or rate-limits requests, readers can open the releases there.
