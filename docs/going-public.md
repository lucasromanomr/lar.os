# Going public

The checklist for turning the private `lucasromanomr/lar` into the public `lucasromanomr/lar.os`. Everything in the repository is ready first; the repository settings come **last**, and only the owner can change them (`scripts/go-public.sh` runs them with the GitHub CLI).

## 1. Ready in the repository

- [x] License: PolyForm Strict 1.0.0 with a contribution permission ([LICENSE.md](../LICENSE.md), [LICENSING.md](../LICENSING.md)), [CLA.md](../CLA.md), `license` in `Cargo.toml`
- [x] [CONTRIBUTING.md](../CONTRIBUTING.md), [SECURITY.md](../SECURITY.md), issue forms, pull request template with the CLA box, `CODEOWNERS`
- [x] Tests for server and web with one command (`scripts/ci.sh`; [testing.md](testing.md))
- [x] CI workflow (`.github/workflows/ci.yml`) with the checks **server** and **web**, skipped while private
- [x] Release workflow (`.github/workflows/release.yml`), `scripts/build-release.sh` (arm64 + x86_64), `scripts/release.sh` ([releasing.md](releasing.md))
- [x] In-app updater following GitHub Releases on the Stable or Beta channel ([features/updates.md](features/updates.md))
- [x] Project page in `site/` (what LarOS is, how it works, install), published by `.github/workflows/pages.yml`
- [x] One-line installer `deploy/get.sh`, requirements and install/update/remove guide ([install.md](install.md))
- [ ] No secrets in the history (checked: no tokens or keys; only private LAN addresses in tests)
- [ ] Decide about the e-mail address in old commits (below)

## 2. E-mail address in commits

Squash merges made through the GitHub website or API are authored with the account's primary e-mail unless *Keep my email addresses private* is on. Once the repository is public, anyone can read those addresses in the history.

- Turn on **github.com/settings/emails › Keep my email addresses private** (and *Block command line pushes that expose my email*) so new merges use the `noreply` address.
- Old commits keep the address unless the history is rewritten (`git filter-repo --mailmap`) and force-pushed **before** going public. Rewriting changes every commit hash; open pull requests must be rebased afterwards.

## 3. Repository settings (owner, in order)

Run `scripts/go-public.sh` on the Mac, or do the same by hand:

1. **Rename** to `lar.os` (Settings › General › Repository name). GitHub accepts the dot and redirects the old name; the updater and installer already use `lucasromanomr/lar.os`.
2. **Merge settings**: only *Allow squash merging* (title = PR title), *Automatically delete head branches*.
3. **Actions**: allowed; workflow token read-only; Actions cannot approve pull requests.
4. **Visibility**: Settings › General › Danger zone › Change visibility › Public. From now on Actions minutes are free and `ci.yml` runs on every pull request.
5. **Security**: private vulnerability reporting, Dependabot alerts and security updates, CodeQL default setup and secret scanning with push protection on (free on a public repository).
   **Pages**: Settings › Pages › Source = GitHub Actions; `.github/workflows/pages.yml` publishes `site/` to `https://lucasromanomr.github.io/lar.os/`.
6. **Protect `main`** (Settings › Branches, after step 4: free private repositories cannot use protection):
   - require a pull request with 1 approval from a code owner (`CODEOWNERS` = the owner), dismiss stale approvals;
   - require the status checks `server` and `web`, branch up to date;
   - require conversation resolution and linear history; no force pushes, no deletion.
   - Only the owner has write access, so only he can merge. He cannot approve his own pull requests (GitHub forbids it), so for those he merges as admin after the checks pass.
7. **Copilot code review and "Assign to Copilot" stay off** (no ruleset; automatic review off in the account's Copilot settings): they spend paid Copilot credits.

## 4. After going public

1. Push any branch or open a pull request and check that **server** and **web** run and pass.
2. Publish the first release (`scripts/release.sh prepare 0.2.0-beta.1`, then `publish`; [releasing.md](releasing.md)) and check its four files.
3. On a test machine: `curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | sudo bash -s -- --beta`.
4. On the Pi: set Settings › General › channel to Beta and check that the update appears and installs.
