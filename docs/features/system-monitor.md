# System monitor

## Goal
Show, in the LarOS interface, how the server is doing right now: how much processor and memory is in use, how much space is left on each disk, how much traffic goes through each network interface, the board temperature and which processes are running. The target is the Raspberry Pi 5, so collection has to be cheap.

In app views up to 480 px wide, the Overview, Apps, Processes and Disks controls use two columns. The keyboard arrow keys move through the sections in reading order.

## Routes
All live under `/api/v1/system` and, like the rest of `/api/v1`, require a session once login exists.

| Route | What it returns |
|---|---|
| `GET /summary` | The existing summary (name, uptime, load, memory). Unchanged. |
| `GET /metrics` | One sample of the metrics (format below). |
| `GET /processes?sort=cpu\|memory&limit=N` | Sorted list of processes. |
| `GET /history?range=hour\|day\|week` | Usage recorded once a minute, averaged per bucket (see History below). |
| `GET /stream` | Server-Sent Events with one metrics sample every 2 s. |
| `GET /addresses` | `{ hostname, names, ips }`: the host name; lower-case names (`<hostname>`, `<hostname>.local`, the Tailscale MagicDNS name while connected); every interface IP (IPv4 and IPv6, `tailscale0` included) except loopback. Cached for 60 s. The UI uses it to open saved addresses of this server through the current one (see [`links.md`](links.md#opening-from-any-address)). Interfaces are read with the `if-addrs` crate (already used for certificates; no process, no text format to parse), the host name from `/proc/sys/kernel/hostname`. A Tailscale failure only drops the MagicDNS name. |

### Metrics
```json
{
  "cpu": { "totalPercent": 12.5, "perCorePercent": [10.0, 15.0, 12.0, 13.0] },
  "memory": { "totalBytes": 0, "usedBytes": 0, "swapTotalBytes": 0, "swapUsedBytes": 0 },
  "disks": [{ "mountPoint": "/", "device": "/dev/nvme0n1p2", "fsType": "ext4", "totalBytes": 0, "usedBytes": 0 }],
  "network": [{ "interface": "eth0", "rxBytesPerSec": 0, "txBytesPerSec": 0 }],
  "temperatureCelsius": 48.3
}
```

### Processes
```json
[{ "pid": 1, "name": "systemd", "user": "root", "cpuPercent": 0.1, "memoryBytes": 12000000, "command": "/sbin/init" }]
```

## Behaviour

### Processor
- Usage comes from the difference between two readings of the kernel counters (`/proc/stat`): busy time divided by the total time elapsed between the readings. Time waiting on disk (iowait) counts as idle.
- There is one value for the whole machine and one for each core.
- The server keeps only the previous reading. The first call after startup has nothing to compare against and answers 0.
- Values are percentages with one decimal place.

### Memory
- Total and used come from `/proc/meminfo`; used is the total minus the available memory (what the kernel can free without swapping to disk).
- Swap: total and used (total minus free).

### Disks
- Lists mounted file systems (`/proc/mounts`) that hold real data: ext2/3/4, xfs, btrfs, vfat, exfat, ntfs (including ntfs3 and ntfs-3g, which shows up as `fuseblk`), f2fs and zfs.
- Ignores virtual file systems (tmpfs, overlay, proc, sysfs, cgroup and the like).
- The same device mounted in several places (bind mounts, subvolumes, Docker volumes) appears only once, at the first mount point.
- Size and usage come from `statvfs` on the mount point. Used is the total space minus the free space, like `df`. A mount point that does not respond is omitted, without failing the response.
- Paths with spaces (encoded as `\040` by the kernel) are decoded.

### Network
- Receive and transmit rates in bytes per second, from the difference between two readings of `/proc/net/dev` divided by the real time elapsed.
- The loopback interface (`lo`) is left out.
- If a counter goes backwards (interface restarted), the rate for that sample is 0.
- The first reading answers 0, as with the processor.

### Temperature
- The highest reading among the thermal zones (`/sys/class/thermal/thermal_zone*/temp`, in thousandths of a degree). With no readable zone, the value is `null`.

### Processes
- Reads each `/proc/<pid>`: name and CPU times from `stat`, owner and resident memory from `status`, command line from `cmdline`.
- User by name from `/etc/passwd`; if the uid is not there, the number is shown.
- `cpuPercent` is the share of the whole machine used by the process since the previous call (one full core on a 4-core Pi gives 25%). On the first call it is 0.
- The command line is cut at 1 KiB to keep the response light.
- Kernel processes have no command line or memory of their own: the command shows up as `[name]` and memory as 0.
- A process that exits during the reading is simply skipped.
- `sort` accepts `cpu` (default) or `memory`, always largest first. `limit` goes from 1 to 500, default 50. A value outside that range or non-numeric answers 400 with `code: "invalid"`.

### Real-time stream
- `GET /stream` answers `text/event-stream`. Each event is named `metrics` and its data is the same JSON as `/metrics`.
- The first sample is sent right on connection; after that, one every 2 s. A keep-alive comment keeps the connection alive behind proxies.
- There is no permanent task: collection only happens while someone is connected and stops when the connection closes.
- If a sample fails, the error goes to the log and the client receives only a comment; the stream continues.

### Apps
The Monitor's Apps tab lists every installed app with its CPU, memory and network use, read from `GET /api/v1/apps/usage` (see [`apps.md`](apps.md)).
- The UI reads again 2 s after each answer (not on a fixed beat, since Docker takes about a second to answer), only while the tab is open.
- Download and upload speeds come from two readings: the change in received and sent bytes divided by the time between the answers. The first reading has no speed yet and shows a dash; so does a reading where a counter went back (a container restarted).
- An app on the host network shows a dash for its traffic, with the reason on hover: its bytes can't be told apart from the server's own.
- A stopped app stays in the list, marked as stopped, with dashes.
- Sort by CPU, memory or network (download plus upload); ties keep the name order so rows don't jump between readings.

### Columns
- The Apps and Processes tables each have a Columns menu. The name column always shows; the others can be turned on and off, and the menu stays open while ticking.
- Apps: CPU, memory, download and upload on by default; total received and sent off. Processes: all on by default.
- The choice is kept per device in `localStorage` (`lar.monitor.columns`), so a phone can show fewer columns than the desktop. On a narrow screen the table scrolls sideways with the name column fixed at the left.

## Edge cases
- Several clients at the same time share the same previous reading. Since rates use the real time between readings, the values stay correct, just with smaller windows.
- Machines without swap answer 0 in the swap fields.
- CPU thermal zones are read first. When they have no reading, LarOS uses Intel `coretemp` (preferring the package reading) or AMD `k10temp` (preferring `Tdie`, then `Tctl`). Machines without a CPU sensor (containers, some VMs) answer `temperatureCelsius: null`.

### History
The Overview has a period switch: **Live** (the last samples of this session, as before), **1 hour**, **1 day** and **1 week**. With a period chosen, each card's chart and its "average · peak" line cover that period; the big numbers stay live. A fifth card, **LarOS itself**, shows how much CPU and memory the LarOS process uses, so the owner can see what the server software costs the Pi.

**Server health** brings three checks together with links to the related Settings pages. Storage highlights the fullest measured filesystem at 80% usage or more, and the critical level starts at 90%. Backups flag unavailable tooling, no plans or runs, unsuccessful runs or tests, and scheduled plans whose last successful run is at least two days old for daily plans or eight days old for weekly plans. Public access counts LarOS-managed Cloudflare publications and Tailscale Funnel entries. The count is a configuration check. Actual reachability can depend on DNS and other network settings. Missing and failed readings are labeled, and readings are refreshed only while the Overview is open.
- A background task records one point a minute in the `system_history` table: CPU share, memory used (as a share of the total), the highest temperature (or none), download and upload of all interfaces together (loopback excluded), and LarOS's own CPU share and resident memory.
- The task has its own metrics probe, so each point is the average of the whole minute and not of the time since some screen last asked. The first tick only primes the probes; the first point is stored a minute later.
- LarOS's own CPU share is its jiffies (`/proc/self/stat`) over the machine's (`/proc/stat`) since the previous reading, the same rule the Processes tab uses: one full core on a 4-core Pi is 25%. Memory is `VmRSS` from `/proc/self/status`.
- Points older than a week are deleted after every insert. A week is 10 080 rows of eight numbers.
- `GET /history` averages whole buckets in SQL: 1-minute buckets for an hour (60 points), 5-minute buckets for a day (288) and 1-hour buckets for a week (168). Buckets start on multiples of their length; minutes when the server was off have no row, so their buckets are missing (the chart joins its neighbours). Temperature averages only the readings that had a sensor.
- `range` defaults to `hour`; anything other than `hour`, `day` or `week` answers 400 `history_range_invalid`.
- The UI reads the chosen period again every minute. With **Live** chosen it still reads the hour, for the LarOS card.

```json
{ "range": "day", "bucketSeconds": 300, "points": [{ "at": 1796950800, "cpuPercent": 12.4, "memoryPercent": 41.0, "temperatureCelsius": 47.5, "rxBytesPerSec": 120000, "txBytesPerSec": 9000, "larCpuPercent": 0.6, "larMemoryBytes": 36000000 }] }
```
