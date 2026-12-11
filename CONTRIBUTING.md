# Contributing to LarOS

Thanks for wanting to help. LarOS is a personal home server written in Rust with a web interface for desktop, iPhone and iPad. Bug reports, ideas, translations and pull requests are welcome.

Please read this page before you open a pull request. It is short, and following it is the fastest way to get a change merged.

## 1. License and the CLA

LarOS is **source-available**, not open source ([LICENSING.md](LICENSING.md)). You may fork it on GitHub to prepare a pull request, but not to run or publish a separate version.

Every pull request must accept the [Contributor License Agreement](CLA.md) by ticking the box in the pull request template. You keep the copyright in your work; the CLA lets the project owner use and relicense it so all of LarOS stays under one license. Pull requests without the box ticked are not reviewed.

## 2. Before you start

- **Bugs**: open an issue with the *Bug report* form first, unless the fix is tiny and obvious.
- **Features**: open an issue with the *Feature request* form and wait for a reply before writing code. The plan in [docs/plan.md](docs/plan.md) says what is planned and in what order; changes outside it may be declined even when they are good.
- **Security problems**: never in a public issue. Follow [SECURITY.md](SECURITY.md).
- **Questions**: use GitHub Discussions when they are enabled, otherwise an issue.

## 3. Clean-room rule (important)

LarOS is inspired by Home io (AGPL-3.0) and CasaOS/ZimaOS, but it must not inherit the AGPL. So:

- **Never** copy, translate line by line or adapt code, CSS, UI text, translations, icons, images or tests from Home io or its forks. Looking at how a feature *behaves* is fine; reusing its source is not.
- New features start with a description in your own words in `docs/features/<feature>.md`; the code is written from that text.
- CasaOS code (Apache-2.0) may be reused with its copyright notice kept and a line added to [CREDITS.md](CREDITS.md).
- New dependencies must be MIT, Apache-2.0, BSD, ISC, Zlib, Unicode or MPL-2.0. Nothing GPL, LGPL or AGPL in the binary or the web bundle.

Pull requests that break this rule are closed.

## 4. Set up

You need:

| Tool | Version |
|---|---|
| Rust | installed with [rustup](https://rustup.rs); the exact toolchain is pinned in `rust-toolchain.toml` and installed on first build |
| Node.js | 22 or newer, with npm |
| Linux or macOS | the server builds on both; some features (disks, network, Samba) only work for real on Linux |
| Docker | optional, for the apps and Store features |

```sh
git clone https://github.com/lucasromanomr/lar.os.git && cd lar.os
cargo run -p lar-server                 # API on http://localhost:3000, data in ./data
cd web && npm ci && npm run dev         # UI on http://localhost:5173, proxying /api to :3000
```

The first visit asks you to create the owner account. To work on the UI without a server, run `VITE_MOCK=1 npm run dev`, which answers from a built-in fake backend.

## 5. How the code is organised

[AGENTS.md](AGENTS.md) is the single guide for people and coding agents. Read at least sections 1 to 4 and 7. In short:

- A Cargo workspace with clean-architecture layers: `domain` → `application` → `infrastructure` / `api` → `server`, checked by `scripts/check-architecture.sh`.
- A feature is a folder with the same name in every layer: one use case, adapter or HTTP handler per file.
- Errors cross layers only as `DomainError`; user-facing errors carry a stable `code` the UI translates.
- The web UI (`web/`) uses only its own design system in `web/src/design/`. Every visible string goes through a translation key in **both** `en` and `pt-BR`.
- TypeScript API types in `web/src/api/generated/` come from the Rust DTOs (`cargo test` writes them); never edit them by hand.

## 6. Tests and checks

New logic ships with tests in every layer it touches (see [docs/testing.md](docs/testing.md)).

```sh
scripts/test.sh      # quick: server tests, then web tests
scripts/ci.sh        # everything a pull request must pass: fmt, clippy, tests, architecture,
                     # generated types, web typecheck, lint, tests with coverage floor, build
```

`scripts/ci.sh` must pass before you open the pull request; the same checks run on every pull request in GitHub Actions. Paste the last lines of its output in the pull request.

## 7. Branches, commits and pull requests

- Branch names: `feature/<topic>`, `fix/<topic>`, `chore/<topic>`, `docs/<topic>`.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org): `fix(files): keep the selection after a rename`.
- Everything in the repository is written in English: code, comments, commits, pull requests and docs. Only the translation catalogs in `web/src/i18n/` hold other languages.
- One topic per pull request, kept small. Large work is split into slices that each leave `main` working.
- Fill in the pull request template. UI changes include screenshots at 390, 820 and 1440 px wide.
- Your branch does not need to be up to date with `main`. If it conflicts with `main`, merge the latest `main` into it (no rebase or force-push).

## 8. Review and merge

- `main` is protected. Every pull request needs the checks **server** and **web** to pass.
- Only the project owner merges, by hand, once the checks are green. Pull requests are always **squash-merged**; the squash title is the pull request title.
- GitHub deletes the head branch automatically after the merge. Don't delete it by hand or push to it again, and don't reuse its name: start new work from a fresh branch off `main`.
- Reviews look at correctness, security, tests, size of the change, and the clean-room rule.

## 9. Translations

LarOS speaks English (`en`) and Brazilian Portuguese (`pt-BR`). Translation fixes are welcome: edit both files in `web/src/i18n/` and keep the keys in the same order. A new language is a larger change; open an issue first.

## 10. Behaviour

Be kind and assume good intent. Harassment, insults and discrimination are not tolerated in issues, pull requests or discussions; the owner may remove such content and block its author.
