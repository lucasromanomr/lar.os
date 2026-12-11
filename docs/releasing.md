# Releases and betas

## Channels and versions

| Channel | Versions | Who gets them |
|---|---|---|
| **Stable** | `1.2.3` | everyone by default |
| **Beta** | `1.3.0-beta.1`, `1.3.0-beta.2`, … | servers set to Beta in Settings › General; they also get stable versions, whichever is newer |

Versions follow [semver](https://semver.org): a beta is lower than the stable version it leads to (`1.3.0-beta.2` < `1.3.0`). The version lives in one place, `[workspace.package] version` in `Cargo.toml` (also copied to `web/package.json`); the running server reports it, and the updater compares it with the releases.

## What a release is

A GitHub Release with tag `v<version>`, marked **pre-release** for betas, whose notes come from `docs/releases/<version>.md`, with four files:

```
lar-<version>-aarch64.tar.gz         Raspberry Pi 4/5 and other arm64 machines
lar-<version>-aarch64.tar.gz.sha256
lar-<version>-x86_64.tar.gz          PCs
lar-<version>-x86_64.tar.gz.sha256
```

Each archive holds one folder `lar-<version>-<arch>/` with `bin/lar`, `web/`, `install.sh`, `uninstall.sh`, `lar.service`, `lar.env.example`, `backup-homeio.sh`, `INSTALL.md`, `LICENSE.md`, `LICENSING.md` and `VERSION`. `scripts/build-release.sh` builds them (cross-compiled with cargo-zigbuild against glibc 2.31; never on the Pi).

These names are a contract: the in-app updater (`docs/features/updates.md`) and the installer (`deploy/get.sh`) look for exactly them.

## Cutting a release

The owner runs these commands from his machine with the GitHub CLI signed in.

```sh
scripts/release.sh prepare 0.2.0-beta.1    # branch chore/release-0.2.0-beta.1: version bump + notes file
# open the PR, wait for the checks, squash-merge it
git switch main && git pull
scripts/release.sh publish                 # start the packaged release for v0.2.0-beta.1
```

- In a **public repository**, `publish` creates `v<version>` from `origin/main` and pushes the tag. The Release workflow builds both archives and their checksum files, then publishes the GitHub Release with all four files. Use `gh run watch --exit-status` and select the Release run for the tag.
- In a **private repository**, `publish` builds both archives and their checksum files locally, then publishes the GitHub Release with all four files. GitHub Actions jobs are skipped to save paid minutes.

For a public repository, run **Actions › Release › Run workflow** with `tag` set to an existing `v<version>` to rebuild its packages. The workflow replaces the files if the release exists, or publishes it with the files if it is missing.

## Beta to stable

1. Betas `1.3.0-beta.N` go to the Beta channel while they are tested (the owner's own server runs Beta).
2. When a beta is good, `scripts/release.sh prepare 1.3.0` and `publish`: the same code as the last beta, now on Stable.
3. Fixes for a stable version are `1.3.1`, released the same way.

## Checks before publishing

- [ ] `scripts/ci.sh` green on `main`
- [ ] Notes in `docs/releases/<version>.md` say what changed in plain words, with anything the user must do
- [ ] For a stable release: the last beta ran on a real Raspberry Pi for at least a day
- [ ] After publishing: the four files are attached, and a server on the channel shows the update
