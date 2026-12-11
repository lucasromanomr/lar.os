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
- **Console** (third slice): the machine's screen in the browser, with keyboard and mouse.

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
  owner keeps them, the disk files that live in LarOS's own VM folder. Disks elsewhere (an ISO in
  Files, a disk made by another tool) are never deleted.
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
| `GET /api/v1/vms` | — | 200 `{ support: { ready, arch, problems[], cpus, memoryMib }, machines: [...] }` |
| `POST /api/v1/vms/{name}/power` | `{ action: "start" \| "shutdown" \| "forceOff" \| "restart" }` | 204 |
| `PUT /api/v1/vms/{name}/autostart` | `{ on }` | 204 |
| `DELETE /api/v1/vms/{name}?keepDisks=true` | — | 204 |

Rule codes: `vms_not_ready` (503, the host cannot run machines), `vm_already_running` (409),
`vm_not_running` (409), `vm_running` (409, delete a running machine), `vm_name_invalid` (400).
Support problems: `vms_arch_unsupported`, `vms_no_hardware_virtualization`,
`vms_virtualization_off`, `vms_kvm_missing`, `vms_libvirt_missing`, `vms_libvirt_stopped`,
`vms_qemu_missing`, `vms_firmware_missing`.

## Slices
1. Support check, list, power actions, autostart, delete, the app with its support card.
2. New machine: ISO from Files, ready images (Home Assistant OS), disks, network mode.
3. Console in the browser (noVNC over a WebSocket bridged to the machine's local VNC port).

## Out of scope for now
USB and PCI passthrough, snapshots, live migration, editing a machine after it is made.
