# Testing

Every layer of LarOS has unit tests. Run both suites locally before a PR. GitHub Actions
runs the same `server` and `web` checks on every PR (see AGENTS.md section 9).

## How tests are organised

| Layer | Where | What a test does |
|---|---|---|
| `lar-domain` | `#[cfg(test)] mod tests` in the same file | Checks value objects and rules (validation in constructors, parsing, decisions) with plain values. |
| `lar-application` | Same file as the use case; fake ports in `<feature>/fakes*.rs` | Runs the use case against fake ports (structs that implement the trait) and checks results and calls. |
| `lar-infrastructure` | Same file as the adapter | Uses real fixtures: `tempfile` folders, fake `/proc` trees, `db::memory()`, recorded command output. No file-system mocks. |
| `libs/*` | Same file, fixtures in `libs/<name>/tests/fixtures/` | Parsers and renderers on sample input. |
| `lar-api` | `crates/api/tests/<feature>.rs`, shared helpers in `crates/api/tests/support/` | Mounts only `<feature>::routes(state)` with fake ports and calls it with `tower::ServiceExt::oneshot`: success, validation errors, error codes. The session check lives in tests that install `lar_api::protect` (`support/no_session.rs`). |
| `lar-server` | Same file | Configuration parsing and the background loops that have logic of their own. |
| Web logic | `*.test.ts` next to the file | Pure functions and stores with Vitest. |
| Web hooks | `*.test.ts` next to the hook | `renderHook` from Testing Library; the network is faked with `setTransport` (`web/src/api/client.ts`), `vi.spyOn(<feature>Api, ...)` or `vi.mock`. |
| Web components | `*.test.tsx` next to the component | Testing Library: what the user sees and does (roles, labels, keyboard), with text looked up through `t(...)`. |
| Web browser | `web/e2e/*.e2e.ts` | Chromium checks first-run keyboard use and layout at 390, 820 and 1440 px, language selection, and retry after a failed language asset request. |

Tests that need a browser DOM start with `// @vitest-environment happy-dom`; the rest run in Node.
happy-dom does no layout, so tests stub `getBoundingClientRect` or `ResizeObserver` when a
component measures itself.

## Running them

| Command | What it runs | When |
|---|---|---|
| `scripts/test.sh` | `cargo test --workspace`, then `npm test` in `web/` | While working: fast feedback, no fmt, clippy or build. Extra arguments go to `cargo test` (`scripts/test.sh files::`). |
| `scripts/ci.sh` | fmt, clippy `-D warnings`, default Rust tests, architecture and migration checks, generated types, web typecheck, lint, coverage, build and installer fixtures | Before every PR; the result goes in the PR description. |
| `scripts/ci.sh backups` | Real restic integration tests, including a verified settings copy | Backup, file storage or settings-transfer changes. |
| `scripts/ci.sh backup-recovery` | Recovery across two trial servers, retry after a failed restore and an offline settings import | Run with restic installed in the system executable path. |
| `scripts/ci.sh docker` | App install, settings and Compose edits, failed tag and update, rollback and removal on real Docker. An HTTP trial verifies active image tags, reset and notification history without an open browser. | Apps, Store or Compose changes. Run against a disposable daemon. |
| `scripts/ci.sh uploads` | Member isolation, group revisions, send-only links, direct and resumed HTTP uploads and a non-root Docker reader | Files, request or app access changes. Use a disposable daemon with access to the test's temporary directory. |
| `scripts/ci.sh installer` | Readiness report, release availability fixtures and the site's bilingual prompt | Installer or site changes. Run `npm ci --prefix web` first. |
| `npm --prefix web run lint:design -- origin/main` | Design tokens, colors, continuous corners, fields and spacing | Web source, design check and package changes. |
| `scripts/coverage.sh` | Both suites with coverage | When checking what a change leaves untested. Slow (the server is rebuilt with instrumentation). |
| `cd web && npm run coverage` | Web tests with coverage and the floor | Web only. |

`scripts/coverage.sh` needs `cargo-llvm-cov` once:

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
```

Reports land in `<target>/llvm-cov/html/index.html` and `<target>/llvm-cov/lcov.info` for the
server (`<target>` is `CARGO_TARGET_DIR`, or `target`), and in `web/coverage/` for the web
(git-ignored). Route tests, `tests/` folders and fake ports (`fake.rs`, `fakes*.rs`) are left out
of the server numbers; the development fake backend (`web/src/api/mock*`) is left out of the web
numbers.

## Targeted checks in pull requests

The required `server` and `web` jobs always run. They use `scripts/ci-areas.sh` to select
additional steps from the net changes against the PR base. Shared Rust dependencies,
migrations and server wiring select both real integrations. A partial checkout that cannot
compare the base selects the extra checks. Design checks always scan the whole web app.

- The backup step installs restic and rclone. It exercises encrypted downloads and uses a local rclone alias for uploads without cloud credentials.
- The Docker step needs a reachable daemon and Compose. It runs the app rollback fixture.
  When restic is available on the server path, the HTTP test also disconnects a backup
  destination before a tag change, retries the change, recovers a document and checks
  that the newer version survived. Changes to protected update handling select both
  the Docker and backup jobs. The Store plan check reports recorded install and restore
  dates by architecture in the job summary.
  Tests that install a mutable third-party catalog remain available separately.
- Changes to the updater, package scripts or Vite entry files and static resources run a web OTA integration.
  Run `bash scripts/test-package-delta.sh` with zstd, gzip and Python 3.11+ to test the differential
  download, including modified files and corrupt patches. The interface test builds revision 1,
  downloads it over loopback, verifies the checksum and restores the original UI
  in a temporary directory. See [releasing.md](releasing.md#optional-interface-revisions) for the commands.
- The installer and site step exercises both standalone flags, required backups, the current and
  previous manifest headers, checksum failures, package availability and the browser clipboard.
- The web job runs `python3 -B scripts/check-public-copy.py` on every PR. It checks documentation,
  website content and both translation catalogs against the product names listed in Credits.
  API identifiers, compatibility aliases and user-provided data are separate from this check.
- The design step runs on changes to web sources, the checker or the package files.
  It scans all stylesheets and parses TS/TSX with Vite. It checks static variable references
  against DS definitions, local declarations, inherited properties and runtime assignments.
  Color literals belong under `src/design/tokens`. Application forms use public DS fields.
  File upload controls, hidden inputs and range sliders keep their native semantics.
  It rejects fixed nonzero spacing outside the token definitions, missing tokens and rounded
  boxes without a matching continuous corner. Only true circles and square edges are exempt.
- The browser step runs when the built app or its browser tests change. From `web/`, run
  `npm ci`, `npx playwright install --with-deps chromium`, `npm run build` and `npm run test:browser`.
  Set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` to use an installed Chromium. The suite starts Vite
  preview on `127.0.0.1:4173`. HTML reports are in `web/playwright-report/`, and failed test
  screenshots and traces are in `web/test-results/`. The app lifecycle test keeps Store and
  Apps open together and follows one app through download, completion and removal in both
  windows and the Dock. It uses a controlled event stream without a Docker dependency.

## Coverage today

Lines covered, measured with `scripts/coverage.sh` in December 2026.

### Server

| Crate | Lines |
|---|---|
| `lar-domain` | 98.0% |
| `lar-application` | 94.6% |
| `lar-api` | 91.9% |
| `lar-compose` (`libs/compose`) | 92.1% |
| `lar-infrastructure` | 85.7% |
| `lar-server` | 36.6% |
| **Total** | **89.6%** |

What stays uncovered on purpose, because it needs the real system and is exercised on the Pi:

- `lar-server`'s `main.rs` and `*_wiring.rs`: the composition root that builds every adapter.
- Adapters that only talk to a live daemon: NetworkManager over D-Bus
  (`network_manager_control.rs`), the Docker engine (`bollard_engine.rs`,
  `bollard_docker_space.rs`), and the parts of the Tailscale, Samba account and certificate
  clients that run the real command or reach the real service. Their argument building and output
  parsing are tested.

### Web

| Area | Lines |
|---|---|
| `design/` (design system) | 93.4% |
| `shell/wm` (window manager) | 99.4% |
| `welcome/` | 94.7% |
| `lib/` | 87.6% |
| `apps/terminal` | 89.6% |
| `shell/common` | 81.3% |
| `auth/` | 64.4% |
| `pwa/` | 54.2% |
| `apps/installed` | 53.8% |
| `shell/handheld` | 52.5% |
| `apps/files` | 50.1% |
| `apps/settings` | 49.4% |
| `shell/desktop` | 45.8% |
| `api/` | 41.7% |
| `apps/store` | 25.7% |
| `apps/monitor` | 18.0% |
| **Total** | **57.6%** (statements 56.9%, branches 51.0%, functions 47.5%) |

Pure logic files (`*.ts` outside hooks) are nearly all covered. Most of what is left is large
screen components (`Desktop.tsx`, `Files.tsx`, `Store.tsx`, the Settings pages) whose behaviour
lives in hooks and pure functions that are tested on their own, and thin `api/*.ts` wrappers.

### Coverage floor

`web/vite.config.ts` sets `coverage.thresholds` a few points under the numbers above, and
`npm run check` (so `scripts/ci.sh`) runs the tests with coverage: a change that drops web
coverage under the floor fails. Raise the floor when coverage grows; never lower it to make a
change pass. The server has no enforced floor because an instrumented build is too slow for every
run; check `scripts/coverage.sh` when a change adds server code.

## Rules for new code

- New code ships with its tests in the same PR, in every layer that has logic (AGENTS.md
  sections 3 and 8): a value object or rule gets unit tests, a use case gets tests with fake ports,
  an adapter gets fixture tests, a handler gets success and validation-error route tests, a web
  hook or component with behaviour gets a Testing Library test.
- Security-sensitive code always has tests for the refusals, not only the happy path: path
  resolution, sessions, rate limits, input parsing, command arguments.
- A test checks behaviour someone relies on. Do not add tests that only execute lines to move a
  number.
- A bug fix comes with the test that would have caught it.
