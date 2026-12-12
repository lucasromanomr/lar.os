# Android ARM64 server (experimental, stage 6)

One Android package supplies its own Linux guest, the released ARM64 server, web
interface, local Store, Docker Engine and Compose. A tablet or phone must run
an Android userspace that accepts arm64-v8a. There is no host root, cloud
account, remote Docker socket, developer mode or second app.

Start is explicit. The launcher unpacks verified assets to private storage,
creates the sparse data disk once, and runs the emulator as a child process.
The server, settings, credentials and container volumes live inside this
disk. A second start must reuse it, including after a force-stop. An incomplete
first extraction must not be mistaken for a valid disk. A package update must
never silently replace an existing disk. An Android uninstall removes private
storage, so a backup must leave the device first.

Keep the panel on loopback, forward only guest web ports needed for installed
apps and keep the VM control socket private. A VM administrator controls the
guest, not the Android host. The launcher waits for Docker, Compose and the
panel before reporting readiness. Stopping requests orderly guest shutdown
before terminating a stuck emulator. Stop must also work during preparation.

A successful guest boot in a Linux emulator does not establish Android device
compatibility. Test package installation, process execution under Android
SELinux and seccomp, app installs, screen-off operation, restarts and resource
pressure on physical devices before calling this supported. Android may stop
a foreground service. Hardware access, automatic boot, LAN exposure and
uninterrupted operation are outside this prototype.

## Minimal emulator

The guest boots a kernel directly and uses a raw disk, serial console,
user-mode networking and a monitor socket. Build only the ARM64 system
emulator for this workload. Exclude audio, remote displays, SSH and HTTP
disk clients. Check the resulting dependency graph before packaging.
Distributing a test build requires review of the exact resulting files.

## Owner evaluation package

Prepare an ARM64 alpha in a GitHub draft release separate from the Linux updater.
Keep test signing separate from local evaluation credentials. Check the signed
package, source archives and installation instructions before sharing a release.
Keep the disk intact across restarts. Installation instructions must cover
device compatibility, owner enrollment, loopback access, stopping, and data loss
on removal. A draft must stay unpublished until distribution review is complete.
