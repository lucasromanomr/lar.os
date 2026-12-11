# AGENTS.md: how to work on LarOS

The single guide for any agent (Claude Code, Codex, Cursor...) and for people. `CLAUDE.md` only imports this file.

LarOS is a personal home server written in Rust: Docker apps, files, system monitor, network, backup and a web UI for desktop, iPhone and iPad. The target is a Raspberry Pi 5 (arm64, 8 GB). The repository belongs to Lucas Romano and is source-available under PolyForm Strict 1.0.0 with a contribution-only permission ([LICENSING.md](LICENSING.md)); outside contributions come in under the [CLA](CLA.md) and follow [CONTRIBUTING.md](CONTRIBUTING.md).

Internal identifiers (`lar-*` crates, the `lar` binary, `LAR_*` variables, `lar_session`, `/opt/lar`, Docker labels `lar.*`) keep the short name on purpose; see [ADR 0006](docs/adr/0006-product-name-laros.md).

The work plan, with stages and owners, is in [`docs/plan.md`](docs/plan.md). Before starting any task, find its stage and what it must not touch.

---

## 1. Rules that never change

### Language
- **Everything in the repository is English**: code, identifiers, comments, doc comments, log and error messages, test names, commit messages, branch names, PR titles and descriptions, `docs/`, ADRs, this file, skill notes and scripts.
- The only non-English text lives in the UI translation catalogs (`web/src/i18n/*.json`).
- Conversations with Lucas happen in Portuguese, outside the repository.

### Languages of the product (i18n)
- LarOS is multilingual. Supported languages: **English (`en`) and Brazilian Portuguese (`pt-BR`)**, and only these two for now.
- Every user-visible string goes through a translation key with both languages filled in. No literal text in components, including `aria-label`, `title`, placeholders, toasts and empty states.
- API errors shown on screen: the server returns a stable `code` (and optional `params`); the UI maps `code` to a translation key. The `error` text in the body is English and meant for logs and developers, never shown raw.
- Dates, numbers, sizes and durations are formatted with `Intl` in the user's language.

### Authorship and history
- Commits authored by `Lucas Romano <3859282+lucasromanomr@users.noreply.github.com>`. Configure it in the clone before the first commit.
- **No AI trace**: no `Co-Authored-By: Claude`, no "Generated with Claude Code", no footers or mentions in commits, PRs, comments or any text.
- Branches: `feature/<topic>`, `fix/<topic>`, `chore/<topic>`, `docs/<topic>`. **Never** `claude/...` or agent initials.
- Commit messages follow Conventional Commits: `feat(files): stream downloads with range support`.
- **PRs are merged with squash merge only.** Never a merge commit, never rebase-merge. The squash commit title is the PR title plus `(#N)`.

### Clean-room rewrite (license)
LarOS is inspired by Home io (doctor-io/homeio, **AGPL-3.0**) and by CasaOS/ZimaOS (IceWhale, CasaOS **Apache-2.0**), but does not inherit the AGPL. Therefore:

1. **Never** copy, translate line by line or adapt code, CSS, UI text, translations, icons, images or tests from Home io. This also applies to the fork `lucasromanomr/homeio`.
2. Home io may be used to understand **what** a feature does and how it looks. Matching the look and behaviour is the goal; reusing its source is not. Before implementing, write `docs/features/<feature>.md` in your own words: goal, behaviour, rules and edge cases. The implementation starts from that text, not from Home io's code.
3. CasaOS code may be reused, keeping the original copyright notice in the file and adding a line to `CREDITS.md`.
4. Dependencies only with permissive licenses: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, MPL-2.0. Nothing GPL, LGPL or AGPL linked into the binary or bundled in the UI. External programs called as a process or container (Docker, ffmpeg, Samba, smartctl, Immich ML) are fine.

### Always the latest versions
- Rust: the latest stable toolchain, pinned in `rust-toolchain.toml`, edition 2024.
- Web: the latest React, React DOM, Vite, Vitest and **TypeScript 7**. Tools that still need the TypeScript 6 API (e.g. ESLint plugins) are avoided; lint uses oxlint.
- Every dependency at its latest compatible release. Bumping is a `chore/deps-*` PR with `scripts/ci.sh` green. Don't add a dependency that is unmaintained or pinned to an old major.

### Security
- LarOS runs as root on the server. Treat every input coming from the network as hostile.
- File paths: always resolve inside an allowed root and reject `..`, symlinks pointing outside and absolute client paths.
- External processes: `tokio::process::Command` with separate arguments. **Never** build a command with `sh -c` and user text.
- Secrets (password hashes, tokens, keys) never go to logs or responses.
- Passwords with `argon2`; sessions with random 32-byte tokens (`rand`/`getrandom`), stored hashed.
- `unsafe` is forbidden in the whole workspace (`unsafe_code = "forbid"`).

---

## 2. Architecture

Clean architecture with single responsibility. Cargo workspace; dependencies always point inward:

```
server  ──►  api  ──►  application  ──►  domain
   └──────►  infrastructure  ─────────────►  domain
                   └──────►  libs/* (reusable, know nothing about LarOS)
```

| Crate | Contains | Must not depend on |
|---|---|---|
| `lar-domain` | Entities, value objects, `DomainError`, **ports** (traits) | tokio, axum, sqlx, any I/O, other LarOS crates, libs |
| `lar-application` | Use cases: **one per file**, a struct with `new` and `execute` | axum, sqlx, tokio (except in tests), infrastructure, api |
| `lar-infrastructure` | Adapters: **one per file**, each implements a port; `db.rs` with SQLite | server frameworks (axum, tower-http), application, api |
| `lar-api` | axum routes (**one handler per file**), DTOs, `error.rs` | infrastructure, sqlx |
| `lar-server` | Composition root: reads `Config`, builds adapters, wires use cases and `AppState`, serves HTTP and the UI | (anything) |
| `libs/*` | Reusable libraries (see [ADR 0005](docs/adr/0005-reusable-library-crates.md)) | any `lar-*` app crate |

`scripts/check-architecture.sh` checks these rules and fails when one is broken. HTTP **clients** (`hyper`, `reqwest`) are allowed in infrastructure; HTTP **server** frameworks are not.

### Reusable library crates (`libs/`)
Code that solves a general problem with no knowledge of LarOS's domain (a format parser, a protocol client, a `/proc` reader, a compose renderer, a foreign-system importer) lives in its own crate under `libs/<name>/`, named `lar-<name>`, with its own README, docs and tests. Infrastructure adapters wrap it to implement a domain port. Extract only when the code is self-contained and stable; see ADR 0005 for the criteria and the current list.

### Feature = the same module in every layer
A feature (`system`, `auth`, `files`, `terminal`, `apps`...) is a folder with the same name in each crate:

```
crates/domain/src/files/          mod.rs, entry.rs (entity), file_store.rs (port)
crates/application/src/files/     mod.rs, list_directory.rs, upload_file.rs ...
crates/infrastructure/src/files/  mod.rs, local_file_store.rs
crates/api/src/files/             mod.rs (FilesState + routes), list.rs, upload.rs ...
crates/api/tests/files.rs         route tests
docs/features/files.md            feature description in our own words
```

### Recipe: add a feature
1. Write `docs/features/<feature>.md`.
2. **Domain**: entities and value objects (validation in the constructor, newtypes instead of loose `String` when there is a rule) and the port as a trait:
   ```rust
   /// Reads and changes files below the configured root.
   #[async_trait]
   pub trait FileStore: Send + Sync {
       /// Lists the direct children of `dir`.
       async fn list(&self, dir: &RelativePath) -> Result<Vec<Entry>, DomainError>;
   }
   ```
   A port exists only when something from the outside world (disk, process, database, network, clock, randomness) is behind it.
3. **Application**: one file per use case, receiving ports as `Arc<dyn Port>`, with tests using fake ports in the same file.
4. **Infrastructure**: the adapter, with tests on fixtures (`tempfile`, fake `/proc`, `db::memory()`).
5. **API**: in `api/src/<feature>/mod.rs`, the `<Feature>State` struct with the use cases and `pub fn routes(state: <Feature>State) -> Router`, which applies its own state; handlers take `State<<Feature>State>`, never the whole `AppState`. One file per handler with its DTO (`#[derive(Serialize, TS)] #[serde(rename_all = "camelCase")] #[ts(export)]`). Tests in `crates/api/tests/<feature>.rs` mount only `Router::new().nest("/api/v1/<feature>", <feature>::routes(state))` with fake ports and use `tower::ServiceExt::oneshot`.
6. **Registration** (the only shared files; touch only your line):
   - `crates/api/src/state.rs`: a field `pub <feature>: crate::<feature>::<Feature>State`.
   - `crates/api/src/lib.rs`: `pub mod <feature>;` and a `.nest("/api/v1/<feature>", <feature>::routes(state.<feature>))` inside the `protect(...)` group (routes that need a session).
   - `crates/server/src/main.rs`: building the `<Feature>State`.
   - `crates/*/src/lib.rs`: `pub mod <feature>;`.
   - Root `Cargo.toml`: new dependencies in `[workspace.dependencies]`, alphabetical within the block.
   - Migrations: timestamps must be unique across branches; check `origin/main` before naming one.
7. Run `cargo test` to regenerate the TypeScript types and commit `web/src/api/generated/`.

### Errors
- `DomainError` (in `lar-domain`) is the only error type that crosses layers: `Invalid`, `NotFound`, `Conflict`, `Rule`, `Unauthorized`, `Forbidden`, `RateLimited`, `TrialMode`, `Unavailable`, `Read`, `External`.
- A rule the user can break (a port in use, a bad name, a limit) is a `Rule` with its own code, so the UI can word it in the user's language: `DomainError::conflict("app_port_in_use", "port 8080 is already in use").with("port", 8080)` (or `DomainError::invalid(...)`). The code is snake_case, specific and stable; params carry the values the text shows; the message is the English text for logs. Plain `Invalid(String)`/`Conflict(String)` are kept for errors the user never sees (malformed requests from our own UI).
- Adapters convert their errors with `DomainError::external("docker", e)` or more specific variants.
- `lar-api/src/error.rs` is the only place that maps to HTTP. The error body is described in section 4. 500 errors never show details to the client; the detail goes to the log.
- `thiserror` in libraries, `anyhow` only in `lar-server`. No `unwrap`, `expect` or `panic!` outside tests (clippy warns).

### Async and concurrency
- Runtime `tokio`. Nothing blocking inside `async`: files with `tokio::fs`, heavy CPU work or blocking calls in `spawn_blocking`.
- Background tasks take a `tokio_util::sync::CancellationToken` or end with server shutdown.
- Shared mutable state: prefer messages (`mpsc`, `broadcast`, `watch`) to `Arc<Mutex<_>>`. Never hold a lock across `.await`.
- Any code with `tokio::spawn`, `select!`, locks, channels, atomics or `spawn_blocking` is written and reviewed with the concurrency skills (section 10).

---

## 3. Code quality

The goal is code that is easy to maintain for years. These rules apply to Rust and TypeScript alike.

- **Small files, small units.** One responsibility per file. Rust: aim for files under 200 lines and functions under 50; split before 300. TypeScript: oxlint enforces at most 200 lines per file and 90 per function.
- **Business rules are small and isolated.** A rule (validation, calculation, decision) lives in one place: a domain value object or a pure function, never inside a handler, adapter or React component. It is unit tested on its own.
- **Separate contexts.** A feature never reaches into another feature's internals; it uses that feature's port or public use case. Shared code goes to the domain, a `libs/` crate, or the web design system, not to a grab-bag `utils`.
- **Documentation in the code.**
  - Rust: every public item has a `///` doc comment saying what it does and why; every module has a `//!` header describing its role. `libs/*` crates set `#![warn(missing_docs)]`; the app crates are being brought there (see `docs/plan.md`).
  - TypeScript: every exported component, hook and function has a TSDoc comment; props types document non-obvious fields.
  - Comments explain *why*, not *what*. Shortcuts with a known limit say so (see section 10).
- **Repository documentation.** Each feature has `docs/features/<feature>.md`; each `libs/` crate has a README; architecture decisions go to `docs/adr/`. Docs are updated in the same PR as the code.
- **Tests come with the code.** Unit tests for every business rule on the server and for every component, hook and design-system primitive on the web (section 8).
- **Reuse before writing.** Check the design system (`web/src/design/`), existing domain types and `libs/` before adding something new.

## 4. API conventions

- Prefix `/api/v1/<feature>/...`. `GET /api/health` is outside authentication.
- JSON in `camelCase`. Large numbers (`u64` bytes) come out as `number` in TypeScript (`#[ts(type = "number")]`).
- Dates in RFC 3339 UTC, durations in whole seconds.
- Real time: SSE (`axum::response::sse`) for read-only streams, like metrics; WebSocket only when the client also sends, like the terminal.
- Authentication: cookie `lar_session` (HttpOnly, SameSite=Strict, Secure behind HTTPS). Everything under `/api/v1` needs a session, except `/api/v1/auth/*`. The only routes for visitors without an account live under `/api/public/` (share links, see `docs/features/share-links.md`).
- Large uploads and downloads stream; never load a whole file into memory.
- Error body of every failed request: `{ "error": "English text", "code": "not_found" }`, plus `"params": { "port": "8080" }` (string values, omitted when empty) for a broken rule. A `Rule` puts its own code in `code` (`app_port_in_use`) and answers with the status of its kind: 400 for invalid, 409 for conflict; other errors use the generic codes (`invalid`, `not_found`, `conflict`, `forbidden`, `trial_mode`, `unavailable`, `internal`...). The UI never shows `error`: `web/src/api/errorKey.ts` maps `code` to `errors.<camelCase code>` when the catalog has that key (filling in `params`), then to the screen's own key for the generic codes, then to a fallback. A new rule code ships with its `errors.*` strings in `en` and `pt-BR`. Results that report broken rules without failing (a compose check, a failed job) use the same `code` + `params` shape.
- TypeScript types in `web/src/api/generated/` are generated by `ts-rs` when running `cargo test` and never edited by hand.

## 5. Database

- SQLite via `sqlx` (WAL mode, foreign keys on), file `<LAR_DATA_DIR>/lar.db`. Open with `lar_infrastructure::db::open`; in tests, `db::memory()`.
- Migrations in `crates/infrastructure/migrations/`, named `<YYYYMMDDHHMMSS>_<feature>_<what>.sql`, forward only. Each feature creates only its own tables, prefixed with the feature name (`auth_users`, `auth_sessions`).
- Queries with `sqlx::query`/`query_as` at runtime and `#[derive(sqlx::FromRow)]` on row structs private to the adapter; don't use the `query!` macros (they need a database at compile time).
- Database rows never leave the adapter: convert them to domain entities.

## 6. Configuration

Everything through `LAR_*` variables, read once in `crates/server/src/config.rs`:

| Variable | Default | Use |
|---|---|---|
| `LAR_ADDR` | `0.0.0.0:3000` | HTTP address |
| `LAR_DATA_DIR` | `./data` (production: `/var/lib/lar`) | Database and state |
| `LAR_WEB_DIR` | `web/dist` | Built UI |
| `LAR_FILES_ROOT` | `./data/files` (production: `/DATA`) | Root of the files feature; nothing outside it is reachable |
| `LAR_HTTPS_ADDR` | empty (no HTTPS) (production: `0.0.0.0:443`) | HTTPS listener; certificates per `docs/features/certificates.md` |
| `LAR_SAMBA_CONF` | `./data/samba/lar.conf` (production: `/etc/samba/lar.conf`) | Samba include file that LarOS rewrites from its database (shares, Time Machine) |
| `LAR_STORE_URL` | CasaOS store release zip (`https://github.com/IceWhaleTech/CasaOS-AppStore/releases/latest/download/main.zip`) | Store catalog, a `.zip` or `.tar.gz` in the CasaOS layout |
| `LAR_APPS_PUID` | `1000` | User id apps write their files as (`$PUID` in compose files) |
| `LAR_APPS_PGID` | `1000` | Group id apps write their files as (`$PGID` in compose files) |
| `LAR_TRIAL` | off (`1` or `true` turns it on) | Trial mode next to Home io: network, power, Samba and time-zone changes answer 403 `trial_mode` (see `docs/features/install.md`) |
| `LAR_HOMEIO_ENV` | `/opt/home-server/.env` | Home io settings file read by the migration preview and `lar migrate homeio`; change it when Home io is installed elsewhere |
| `LAR_UPDATE_REPO` | `lucasromanomr/lar.os` | GitHub repository (`owner/name`) LarOS updates itself from; empty turns updates off (see `docs/features/updates.md`) |
| `LAR_VMS_DIR` | `/var/lib/libvirt/images/lar` | Disks of the virtual machines LarOS makes; only disks in it are ever deleted (see `docs/features/virtual-machines.md`) |
| `RUST_LOG` | `info` | Log level (`tracing`) |

A new variable: add the field to `Config`, a row to this table and a default that works in development.

## 7. Web UI (`web/`)

- React (latest) + Vite (latest) + strict TypeScript 7. Components on Radix primitives (`radix-ui`) with our own styling; nothing copied from Home io.
- Look and feel: macOS on desktop (menu bar, Dock, windows with traffic lights and snapping, Finder, System Settings), iOS/iPadOS on handheld, with continuous (squircle) corners. See `docs/features/desktop.md` and `docs/features/design-system.md`.
- **Design system** in `web/src/design/`: tokens, squircle, primitives (components) and layouts. Apps import only from `@/design`; one component per folder with `.tsx` + `.module.css` + test; no colour, spacing or radius outside the tokens.
- Apps in `web/src/apps/<app>/`, one file per component, pure logic in its own `.ts` files with tests, data access in hooks. Shell (desktop, Dock, windows, home screen) in `web/src/shell/`.
- Lint with oxlint (`web/.oxlintrc.json`): at most 200 lines per file and 90 per function, no `any`, no `export default`, no import cycles.
- API calls only through `web/src/api/` (thin `fetch` client) using the generated types.
- Works in three form factors: desktop with windows, iPad and iPhone (touch, safe areas, virtual keyboard). Check at 390, 820 and 1440 px wide.
- All text through translation keys in `en` and `pt-BR` (section 1).
- Scripts in `web/package.json`: `dev`, `build`, `typecheck`, `lint`, `test`, `coverage` (tests with the coverage floor) and `check` (typecheck, lint and coverage together).

## 8. Tests

| Layer | How to test |
|---|---|
| domain | Unit tests of the rules, in the same file |
| application | Use cases with fake ports (structs that implement the trait) |
| infrastructure | Real fixtures: `tempfile`, fake `/proc`, `db::memory()`; no file-system mocks |
| libs | Unit tests in the crate, fixtures under `libs/<name>/tests/fixtures/` |
| api | `crates/api/tests/<feature>.rs` mounting only `<feature>::routes(state)` with `oneshot`, covering success and validation errors; the missing-session check lives in the tests that install the auth middleware (`lar_api::protect`, `crates/api/tests/support/no_session.rs`) |
| web logic | Vitest for pure functions and hooks |
| web components | Vitest + Testing Library for every design-system primitive and app component with behaviour (rendering states, keyboard, accessibility roles) |
| web layout | Playwright screenshots at the three widths when a layout changes |

Non-trivial new logic (loop, parser, security rule, money, file path) always ships with a test. Trivial changes don't need one.

How tests are organised, the current coverage and the web coverage floor are in [`docs/testing.md`](docs/testing.md). `scripts/test.sh` runs the server and web tests only (fast feedback); `scripts/coverage.sh` produces both coverage reports.

## 9. Workflow

### Checks
All validation is one script, run locally before every PR:

```sh
scripts/ci.sh          # server (fmt, clippy -D warnings, tests, architecture, generated types), then web
scripts/ci.sh server   # only the Rust part; scripts/ci.sh web: only the web part
```

`scripts/ci.sh server` also runs cargo-deny (advisories, licenses, bans, sources) using [`deny.toml`](deny.toml).

A PR is opened only with `scripts/ci.sh` passing, and the result goes in the description.

GitHub Actions runs the same script: `.github/workflows/ci.yml` (jobs `server` and `web`, required by the branch protection of `main`) and `.github/workflows/release.yml` (release archives). The repository is public, so Actions minutes are free. Every workflow still keeps the guard `if: ${{ !github.event.repository.private }}`, so nothing runs (and nothing is billed to Lucas) if the repository ever goes private again; do not add workflows without it.

GitHub's security checks stay on by the owner's decision: CodeQL (advanced setup in `.github/workflows/codeql.yml`: on pull requests and weekly on main, not on every push to main; Copilot Autofix suggestions on its alerts), Dependabot alerts and security updates, and secret scanning with push protection. Treat their alerts on a pull request as a failed check. Copilot code review and "Assign to Copilot" (agentic autofix) stay off, because they spend the account's paid Copilot credits.

### Branches, worktrees and PRs
- One plan task = one branch = one PR against `main`. Large tasks are cut into slices, each its own PR, merged as soon as it is green so `main` always shows progress.
- Parallel work uses **one git worktree per task** (`git worktree add ../lar-<topic> -b feature/<topic> origin/main`), never sharing a directory.
- Each task touches only its feature's files, plus the registration lines from section 2. Conflicts in those lines are resolved by whoever integrates, keeping both entries.
- PR with the template `.github/pull_request_template.md`, in English. **Squash merge** after review. Once `main` is protected, only Lucas approves and merges.
- **Branches stay up to date with `main`.** `main` moves fast and its ruleset requires branches to be up to date before merging, so:
  - Start every branch from a fresh `git fetch origin main` (`origin/main`, never a stale local `main`).
  - Right before opening the PR, `git fetch origin main` again and merge it into the branch (`git merge origin/main`), resolve conflicts, run `scripts/ci.sh` and only then push and open the PR. A PR is never opened behind `main`.
  - Before asking for review or merge, and whenever the PR shows "behind" or a conflict, merge the latest `origin/main` again and rerun `scripts/ci.sh` (only `scripts/ci.sh web` or `server` when `main` changed only that side; docs-only changes need no rerun).
  - Update with a merge commit, never a rebase and force-push (force-push is blocked); if history must be rewritten, push it to a new branch name and open a new PR.
- **Merged branches are deleted automatically.** The repository setting "Automatically delete head branches" is on: after a PR is merged, GitHub deletes its branch. Don't delete branches by hand, don't push to a merged branch and don't reuse its name; follow-up work starts on a new branch from a fresh `origin/main`.
- Pull requests with auto-merge on are brought up to date with `main` after every merge by `.github/workflows/update-prs.yml`, which also starts their CI; one that conflicts stays behind until someone resolves it.

### Review
- Every change goes through `/ponytail-review` (correctness, security, load, tests, excess code).
- Concurrency code also goes through `tokio-async-code-review`.
- Before any release: `rust-review` (Trail of Bits skill) on the workspace.
- Reviewers also check the clean-room rule: nothing that looks taken from Home io.

### Definition of done
- [ ] `docs/features/<feature>.md` written or updated, in English
- [ ] Code in the right layers, one use case / adapter / handler per file, small files
- [ ] Doc comments on public items; module headers
- [ ] Tests in every layer that has logic (server and web)
- [ ] All UI text in `en` and `pt-BR`
- [ ] `scripts/ci.sh` green
- [ ] TypeScript types regenerated and committed
- [ ] No dependency with a forbidden license
- [ ] Task marked in `docs/plan.md`

## 10. Agent tooling

- **Plugins** (`.claude/settings.json`): `ponytail` (smallest complete change, review and audit; needs `node` on PATH) and `rust-analyzer-lsp`.
- **Skills** (`.claude/skills/`, list in [`.claude/skills/README.md`](.claude/skills/README.md)):
  - writing Rust: `rust-best-practices`, `rust-patterns`, `idiomatic-rust`, `ownership-not-clone`
  - errors and async: `rust-errors`, `m06-error-handling`, `rust-async-patterns`, `m07-concurrency`
  - concurrency: `tokio-async-code-review` (with `review-verification-protocol`), `async-rust`, `rust-concurrency`. Use them to write and review any code with `tokio::spawn`, `select!`, locks, channels, atomics or `spawn_blocking`.
  - architecture: `clean-architecture`, `hexagonal-architecture`, `solid`
  - web server: `domain-web`
  - tests: `rust-testing`
  - porting features: `port-to-rust`, `rust-refactor`
  - review and security: `m15-anti-pattern`, `rust-review`
  - Pi build: `rust-cross`
  - UI: `vercel-react-best-practices`, `vercel-composition-patterns`, `vercel-react-view-transitions`, `typescript-advanced-types`, `web-design-guidelines`, `accessibility`
- When a skill contradicts this file, this file wins.

### Ponytail inside the architecture
Ponytail asks for the smallest change that solves everything, and it respects the existing structure. The layers above **are** that structure: don't create layers, traits, generics, builders, factories or options beyond them. A shortcut with a known limit gets a comment:

```rust
// shortcut: lists at most 10k entries per directory; paginate if someone hits it.
```

## 11. Build and delivery

- Toolchain pinned in `rust-toolchain.toml` (latest stable, edition 2024).
- Release archives (arm64 and x86_64): `scripts/build-release.sh [aarch64|x86_64]`, cross-compiled with cargo-zigbuild against glibc 2.31. **Never** build on the Pi.
- Releases, betas and the updater contract: [docs/releasing.md](docs/releasing.md). User install guide and requirements: [docs/install.md](docs/install.md); the one-line installer is `deploy/get.sh`.
- `release` profile with thin LTO, `codegen-units = 1` and `strip`.
- Budget on the Pi: idle memory under 60 MB for the whole server; measure whenever a feature adds background tasks.
- Before anything is installed on Lucas's Pi, the existing Home io installation is fully backed up (`scripts/backup-homeio.sh`) and the backup is verified.
