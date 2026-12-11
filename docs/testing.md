# Testing

Every layer of LarOS has unit tests, and both suites run locally with one command before a PR.
The web suite also has Chromium regressions against the built UI.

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
| Web browser | `web/e2e/*.e2e.ts` | Playwright checks first-run keyboard use and layout at 390, 820 and 1440 px, language selection, and recovery after a failed language asset request. |

Tests that need a browser DOM start with `// @vitest-environment happy-dom`; the rest run in Node.
happy-dom does no layout, so tests stub `getBoundingClientRect` or `ResizeObserver` when a
component measures itself.

## Running them

| Command | What it runs | When |
|---|---|---|
| `scripts/test.sh` | `cargo test --workspace`, then `npm test` in `web/` | While working: fast feedback, no fmt, clippy or build. Extra arguments go to `cargo test` (`scripts/test.sh files::`). |
| `scripts/ci.sh` | fmt, clippy `-D warnings`, all Rust tests, architecture and migration checks, generated types, web typecheck, lint, tests with the coverage floor, build | Before every PR; the result goes in the PR description. |
| `scripts/coverage.sh` | Both suites with coverage | When checking what a change leaves untested. Slow (the server is rebuilt with instrumentation). |
| `cd web && npm run coverage` | Web tests with coverage and the floor | Web only. |
| `cd web && npm run build && npm run test:browser` | Chromium tests using the production build and mocked HTTP responses | First-run, language, and responsive layout regressions. |

From `web/`, run `npm ci` and `npx playwright install --with-deps chromium` before the first
browser run. Set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` if using an installed Chromium executable.
The suite starts Vite preview on `127.0.0.1:4173`. Open `web/playwright-report/index.html` for the
HTML report. Screenshots and traces for failing tests are in `web/test-results/`.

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
