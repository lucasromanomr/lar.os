# Releases and betas

## Channels and versions

| Channel | Versions | Who gets them |
|---|---|---|
| **Stable** | `1.2.3` | everyone by default |
| **Beta** | `1.3.0-beta.1`, `1.3.0-beta.2`, … | servers set to Beta in Settings › Software update; they also get stable versions, whichever is newer |

Versions follow [semver](https://semver.org): a beta is lower than the stable version it leads to (`1.3.0-beta.2` < `1.3.0`). The version lives in one place, `[workspace.package] version` in `Cargo.toml` (also copied to `web/package.json`); the running server reports it, and the updater compares it with the releases.

## What a release is

A GitHub Release with tag `v<version>`, marked **pre-release** for betas, whose notes come from `docs/releases/<version>.md`, with four required files:

```
lar-<version>-aarch64.tar.gz         Raspberry Pi 4/5 and other arm64 machines
lar-<version>-aarch64.tar.gz.sha256
lar-<version>-x86_64.tar.gz          PCs
lar-<version>-x86_64.tar.gz.sha256
```

Each archive holds one folder `lar-<version>-<arch>/` with `bin/lar`, `web/`, `install.sh`, `prepare-docker.sh`, `uninstall.sh`, `lar.service`, `lar.env.example`, `backup-legacy.sh`, `INSTALL.md`, `LICENSE.md`, `LICENSING.md` and `VERSION`. `scripts/build-release.sh` builds them (cross-compiled with cargo-zigbuild against glibc 2.31; never on the Pi).

These names are a contract: the in-app updater (`docs/features/updates.md`) and the installer (`deploy/get.sh`) look for exactly them.

## Optional differential downloads

The public workflow selects the latest earlier release on the channel. If no
earlier stable release exists, the first stable release can use its highest
published beta with the same major, minor and patch versions. When a
patch is smaller than the complete download, it also publishes
`lar-<version>-<arch>.from-<previous>.zst` and a `.zst.sha256` sidecar. The
two lines identify the patch and the reference bytes from the previous binary
and bundled web files. The reference comes from the installed server, so it
does not need to keep an old archive. Only the exact version and CPU qualify.

To test locally with Python 3.11+, zstd and GNU gzip, put both complete archives
and their SHA-256 files in one folder. Run `python3 scripts/package-delta.py
<previous.tar.gz> <target.tar.gz>` with the original filenames. The tool decodes
the patch and checks the recompressed archive against the target checksum before
writing the pair. The updater verifies that same checksum before normal installation.
If zstd or gzip is unavailable, files have changed or a patch fails verification,
the server downloads the complete package instead. The installer and older
servers continue to use the full archives.

## Cutting a release

The owner runs these commands from his machine with the GitHub CLI signed in.

```sh
scripts/release.sh prepare 0.2.0-beta.1    # branch chore/release-0.2.0-beta.1: version bump + notes file
# open the PR, wait for the checks, squash-merge it
git switch main && git pull
scripts/release.sh publish                 # start the packaged release for v0.2.0-beta.1
```

- In a **public repository**, `publish` creates `v<version>` from `origin/main` and pushes the tag. The Release workflow builds both archives and their checksum files, checks any smaller patches against the previous release, then publishes the packages, checksums and eligible patches. Use `gh run watch --exit-status` and select the Release run for the tag.
- In a **private repository**, `publish` builds both archives and their checksum files locally, then publishes the GitHub Release with all four files. GitHub Actions jobs are skipped to save paid minutes.

For a public repository, run **Actions › Release › Run workflow** with `tag` set to an existing `v<version>` to rebuild its packages. The workflow replaces the files if the release exists, or publishes it with the files if it is missing.

## Beta to stable

1. Betas `1.3.0-beta.N` go to the Beta channel while they are tested (the owner's own server runs Beta).
2. When a beta is good, `scripts/release.sh prepare 1.3.0` and `publish`: the same code as the last beta, now on Stable.
3. Fixes for a stable version are `1.3.1`, released the same way.

## Verify a candidate on real hardware

Use one ARM64 Raspberry Pi and one x86_64 PC with supported Linux. Use test
data and test accounts. Keep a verified backup and a way back before testing
on a Pi that already runs the previous installation.

Before installing, download the candidate archive and its `.sha256` file on
each machine. Run the package smoke test as a regular user with Python 3.

```sh
python3 scripts/smoke-release.py "lar-0.2.0-beta.3-$(uname -m).tar.gz"
```

The smoke test checks the checksum, package contents and CPU, then starts a
temporary loopback server in trial mode. It checks the web UI and creates an
owner in a temporary database. Add `--check-only` to verify a package for a
different CPU. The release workflow verifies both packages and starts the
x86_64 build before publishing.

Record the candidate version, machine, Linux version and outcome for each
scenario in the release PR.

| Scenario | Pass condition |
|---|---|
| Clean install | Install the candidate, open the address it prints, create the owner and finish the first-run flow. Reboot and sign in again. |
| First app and shared data | Install a small Store app with a compatible image. Upload a test file through Files, make it available to the app intentionally and verify the app can read it. |
| Update and rollback | Update from the previous release and check the new version, settings and test data. On the test machine, exercise a candidate that fails its health check and check that the previous version comes back and serves the same test data. |
| Recovery on another machine | Make a backup to storage that survives loss of the source server. Open that repository on a clean LarOS installation, recover the settings, apps and chosen files, then sign in and open the app and files. |
| Phone and tablet | Open the server in Safari, check the first-run flow and health screen, and verify zoom, the on-screen keyboard and resume from the Home Screen. |

## Checks before publishing

- [ ] `scripts/ci.sh` green on `main`
- [ ] Notes in `docs/releases/<version>.md` say what changed in plain words, with anything the user must do
- [ ] Both candidate archives pass the checksum, contents and CPU checks
- [ ] For a stable release: the real-hardware scenarios pass on ARM64 and x86_64
- [ ] For a stable release: the last beta ran on a real Raspberry Pi for at least a day
- [ ] After publishing: the four required files and any verified patches are attached, and a server on the channel shows the update

## Optional interface revisions

Use this only for reviewed, backward-compatible web fixes on a release that already
ships the OTA adapter and `web/lar-web-version.txt`. The server version stays unchanged.
New APIs, Rust changes, migrations and installer changes require a full release.
Only attach a new pair after testing the UI against the exact tagged server.
The four ordinary release files stay in place.

From a clean checkout of the reviewed fix, use the next unused positive revision.
For example, to build and verify revision 1 on Linux:

```sh
version=$(node -p 'require("./web/package.json").version')
git diff --exit-code "v$version" HEAD -- Cargo.toml Cargo.lock crates libs deploy web/src/api/generated
scripts/build-web-ota.sh 1
(cd dist && sha256sum -c "lar-$version-web.1.tar.gz.sha256")
cargo test --locked -p lar-infrastructure --lib install_built_interface_and_restore -- --ignored
```

The package contains only the Vite build and its server version and revision marker.
Both CPU architectures use the same files. After a successful test, the owner may
attach them with `gh release upload "v$version" "dist/lar-$version-web.1.tar.gz" "dist/lar-$version-web.1.tar.gz.sha256"`.
Never replace an existing revision. Repositories with immutable releases must use
a full release. Confirm that Check now offers the interface update, test Reload page,
then restore the original in Settings. If the interface cannot open, an authenticated
`POST /api/v1/updates/web/0` also restores it. Recheck the server version and session.

## Windows and Android packages

Use fresh, disposable checkouts of the exact stable tag. Download the two
Linux tarballs and their checksum files from that release into a separate
folder and verify their SHA-256 against GitHub's asset digests. Run
`python3 scripts/prepare-hosts.py windows FOLDER` before the Windows build or
`python3 scripts/prepare-hosts.py android FOLDER` before the Android build.
The script checks both archives against the source revision and embeds
their hashes for the release. It changes the disposable checkout only.
The standalone host CI fixtures keep their previous known-good pins.

On a clean Windows runner run `./windows/build.ps1 -Layout -Smoke` and
`./windows/tests/Desktop.ps1`. For Android follow the build and distribution
instructions under `android/`, verify the signed package and provide the
corresponding source files alongside it. Use an explicit test label in the
APK version and filename. Publish the host packages with SHA-256 checksums.
Never change Linux package names or republish a Linux tarball with different
bytes after a launcher has pinned its hash.
