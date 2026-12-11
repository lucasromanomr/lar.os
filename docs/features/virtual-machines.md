# Virtual machines (vms)

## Goal
Run whole operating systems next to the apps: Home Assistant OS with its add-ons, a Windows or
Linux desktop, a router appliance. Home io 2.0, umbrelOS and ZimaOS all offer it; the benchmark
lists it under "Apps and Store". The owner should get Home Assistant OS running in a few clicks,
on a Raspberry Pi 5 (arm64) and on an x86 PC alike, and never be left guessing why something does
not work on their hardware.

## What the owner sees
A **Virtual Machines** app (admins only):
- A **support** card at the top when the machine cannot run virtual machines yet. It says what is
  missing in plain words and how to fix it (turn on virtualization in the firmware, install the
  virtualization packages, start the service). While anything is missing, nothing else can be done.
- The **list** of machines: name, state (running, paused, off, crashed), processors, memory and
  whether it starts with the server. Each row has Start, Shut down, Force off, Restart, the
  "start with the server" switch and Delete.
- **New machine** (second slice): a name, processors, memory, a disk size and where it starts from:
  - an installer ISO chosen from Files;
  - a ready image from a short catalog (Home Assistant OS first), downloaded and unpacked by LarOS,
    with progress;
  - and how it reaches the network: the home network (it gets its own address from the router)
    or a private network behind the server (NAT).
- **Console** (third slice): the machine's screen in the browser, with keyboard, mouse and touch.
  It is the main button of a machine that is on (its power actions move to the menu) and fills
  the app with a toolbar: back to the list, Ctrl+Alt+Del (the browser keeps that combination for
  itself) and full screen where the browser allows it. The picture scales to fit. When the
  connection fails or closes, the app says so and offers to reconnect.

## Behaviour
- LarOS drives libvirt with QEMU/KVM through the `virsh` command (`qemu:///system`), with separate
  arguments and a time limit. No libvirt library is linked into the binary.
- Every machine libvirt knows on `qemu:///system` is listed, also ones made outside LarOS.
- Hardware support is judged from facts about the host (`HostFacts`), by a pure rule:
  - only `x86_64` and `aarch64` hosts are supported (a 32-bit Raspberry Pi OS is not);
  - on x86 the CPU must advertise VT-x or AMD-V (`vmx`/`svm` in `/proc/cpuinfo`); flags present
    but no `/dev/kvm` means virtualization is off in the firmware or the `kvm` module is not loaded;
  - on arm64 there must be a `/dev/kvm` (the Raspberry Pi 5 kernel has KVM built in);
  - `virsh` must exist and answer on `qemu:///system`, `qemu-img` and the QEMU emulator for the
    host's architecture must exist, and so must UEFI firmware (OVMF on x86, AAVMF on arm64),
    because Home Assistant OS and every arm64 guest boot with UEFI.
- Power actions follow the state: Start only from off or crashed (a paused machine resumes),
  Shut down asks the guest to power off (ACPI), Force off cuts it like a power cord, Restart asks
  the guest to reboot. An action that does not fit the state is refused with its own code.
- Delete refuses a running machine. It removes the definition, its UEFI variables and, unless the
  owner keeps them, the disk files that live in LarOS's own VM folder (`LAR_VMS_DIR`, default
  `/var/lib/libvirt/images/lar`, inside libvirt's images folder so QEMU may read it). Disks elsewhere (an ISO in
  Files, a disk made by another tool) are never deleted.
- **Making a machine** is checked first and then runs in the background; the request answers 202
  and the list shows the machine under `creating` with its stage (downloading with a percent,
  unpacking, making the disk, starting) until it boots. A failure stays listed with its reason
  until the owner clears it; whatever was half made is deleted. The list lives in memory, so a
  restart forgets it.
- Rules for a new machine: a name not in use, 1 core up to the host's count, 512 MiB up to the
  host's memory minus 1 GiB kept for the server, a disk from 4 GiB (32 GiB for Home Assistant OS)
  to 4 TiB, and the home network only when the default route goes over a cable.
- **Ready image**: Home Assistant OS comes from the latest release of
  `home-assistant/operating-system` on GitHub (`haos_generic-aarch64-<v>.qcow2.xz` on arm64,
  `haos_ova-<v>.qcow2.xz` on x86-64; only `https://github.com/` links are followed), is unpacked
  with `xz` and grown with `qemu-img` to the asked size (never shrunk).
- **ISO**: a file ending in `.iso` inside the files root, resolved like every Files path (no way
  out through `..` or symlinks). The machine gets an empty qcow2 disk and boots the CD first.
- Every machine: KVM, `host-passthrough` CPU, UEFI with Secure Boot off, virtio disk, network and
  video, USB tablet and keyboard, VNC on `127.0.0.1` only (the console will go through LarOS).
  `virt` machine on arm64, `q35` on x86-64 (CD on SATA so installers see it).
- **Network**: "home network" is macvtap on the wired interface of the default route: the machine
  gets its own address from the router, but the server itself cannot reach it that way (a macvtap
  limit). "Private" is libvirt's `default` NAT network, started only when a machine needs it and
  never set to start at boot, because its DNS server can collide with Pi-hole or AdGuard on port 53.
- Trial mode (`LAR_TRIAL`) refuses every change: libvirt is shared with Home io on that machine.

### Raspberry Pi 5 notes
- Guests must be arm64 (`haos_generic-aarch64-*.qcow2.xz`, not the x86 `ova` image).
- Machines boot with UEFI with Secure Boot off; Home Assistant OS does not boot with it on.
- Raspberry Pi OS boots the Pi 5 with a 16K-page kernel. If a guest does not start on it, the
  owner can boot the 4K kernel (`kernel=kernel8.img` in `config.txt`); LarOS never changes the
  host's kernel by itself.
- libvirt's own NAT network runs a DNS server on its bridge; next to Pi-hole or AdGuard Home the
  home-network mode (macvtap) is the safer default.

## Endpoints
All need an admin session.

| Method and path | Body | Response |
|---|---|---|
| `GET /api/v1/vms` | — | 200 `{ support: { ready, arch, problems[], cpus, memoryMib, homeInterface }, machines: [...], creating: [{ name, stage, percent, errorCode }] }` |
| `POST /api/v1/vms` | `{ name, vcpus, memoryMib, diskGib, source: { kind: "iso", path } \| { kind: "image", image: "homeAssistant" }, network: "home" \| "private" }` | 202 |
| `DELETE /api/v1/vms/creations/{name}` | — | 204, clears a failed creation |
| `POST /api/v1/vms/{name}/power` | `{ action: "start" \| "shutdown" \| "forceOff" \| "restart" }` | 204 |
| `PUT /api/v1/vms/{name}/autostart` | `{ on }` | 204 |
| `DELETE /api/v1/vms/{name}?keepDisks=true` | — | 204 |
| `GET /api/v1/vms/{name}/console` | WebSocket upgrade | 101, then RFB bytes both ways in binary frames |

The console is a plain byte bridge: LarOS asks `virsh vncdisplay` for the machine's display,
connects to `127.0.0.1:5900+N` and copies bytes between that connection and the WebSocket; noVNC
(MPL-2.0, loaded only when a screen opens) speaks RFB in the browser. The VNC server never
listens outside the loopback, so the session cookie and admin check are the only way in, and the
upgrade is refused (403) when the page's `Origin` is not LarOS itself, as for the terminal.
Errors come before the upgrade as plain answers: `vm_not_running` (409),
`vm_console_unavailable` (503, no VNC display), 404 for an unknown machine.

Rule codes: `vms_not_ready` (503, the host cannot run machines), `vm_already_running` (409),
`vm_not_running` (409), `vm_running` (409, delete a running machine), `vm_name_invalid` (400),
`vm_name_taken` (409), `vm_cpus_out_of_range`, `vm_memory_out_of_range`, `vm_disk_out_of_range`,
`vm_iso_invalid` (400), `vm_home_network_unavailable` (409). In the `creating` list:
`vm_image_unavailable`, `vm_image_download_failed`, `vm_private_network_unavailable`,
`vm_create_failed`.
Support problems: `vms_arch_unsupported`, `vms_no_hardware_virtualization`,
`vms_virtualization_off`, `vms_kvm_missing`, `vms_libvirt_missing`, `vms_libvirt_stopped`,
`vms_qemu_missing`, `vms_firmware_missing`.

## Slices
1. Support check, list, power actions, autostart, delete, the app with its support card. ✅
2. New machine: ISO from Files, ready images (Home Assistant OS), disks, network mode. ✅
3. Console in the browser (noVNC over a WebSocket bridged to the machine's local VNC port). ✅

## Out of scope for now
USB and PCI passthrough, snapshots, a touch keyboard and clipboard in the console, live migration, editing a machine after it is made.
