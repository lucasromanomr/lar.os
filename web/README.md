# LarOS web dashboard

The React and TypeScript frontend provides the desktop, app windows,
touch layouts, and settings. The Rust server serves the production
build. [Project website](https://lucasromanomr.github.io/lar.os/) ·
[Linux installation](../docs/install.md) · [Architecture](../docs/architecture.md)

![LarOS desktop with the Files app open](../docs/images/desktop-files.webp)

## Run locally

Use Node.js 22 or newer. For a real backend, first run
`LAR_ADDR=127.0.0.1:3000 cargo run -p lar-server` from the repository root.
Then run these commands in `web/` and open the URL that Vite prints.

```sh
npm ci
npm run dev
```

To preview the interface with sample data, run `VITE_MOCK=1 npm run dev`.
The mock mode is for development.

## Work on the frontend

- Use the [design-system components and tokens](../docs/features/design-system.md).
  Put user-visible strings in both catalogs under [`src/i18n/`](src/i18n/).
- Run `npm run check` for TypeScript, lint, and coverage, and
  `npm run lint:design` to validate design-system usage.
- Run `npx playwright install --with-deps chromium`, `npm run build`, and
  `npm run test:browser` for browser checks. See the
  [testing guide](../docs/testing.md) for the preview server, supported
  viewports, and test output.
