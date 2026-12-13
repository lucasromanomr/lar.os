# Windows host (stage 6)

One Windows executable manages a per-user LarOS installation. Windows 11 x64
and ARM64 use native WSL 2 guests of the matching architecture. The launcher
shows the prerequisites, asks before setup, downloads a verified Ubuntu image
and runs the standard released Linux server inside its own distribution.
The launcher must never use the default distribution to run a command,
unregister a distribution, or shut down all of WSL. Refuse to take over a
distribution with a conflicting name or location. Never replace user data on
restart. Windows drives and interop are disabled inside the dedicated guest.

Install Docker Engine and Compose inside the guest. Keep the panel local,
check its health from Windows, and open the browser only when ready. Leave
the owner in control of starting and stopping the server. Report failures
including missing virtualization, unavailable local ports and failed downloads.
Keep Linux updates separate from Windows launcher releases.

### Unified release packaging

A version shared with Linux must refer to the exact server revision for
both CPUs. Before packaging Windows or the Android test build, verify the
downloaded server archives against the supplied hashes, the checked-out
release revision and the version in the repository. Embed those hashes in
the host installers. The APK must keep an explicit test suffix.
