# Power

## Goal
Control the server's power state from the web UI (restart now, shut down now, a daily or weekly
scheduled restart or shutdown), wake other machines on the local network with Wake-on-LAN, and show
how much energy the server draws and what it costs in the user's currency.

## Routes
All of them live under `/api/v1/power` and require a session.

| Route | What it does |
|---|---|
| `POST /restart` | Restarts the server. Body `{ "confirm": true }`. Answers `202` before acting. |
| `POST /shutdown` | Shuts the server down. Body `{ "confirm": true }`. Answers `202` before acting. |
| `GET /schedule` | The scheduled action (or none) and when it runs next. |
| `PUT /schedule` | Replaces the schedule. |
| `GET /wol/devices` | Saved Wake-on-LAN devices. |
| `POST /wol/devices` | Saves a device: `{ "name": "Desktop", "mac": "AA:BB:CC:DD:EE:FF" }`. |
| `DELETE /wol/devices/{id}` | Forgets a device. |
| `POST /wol/devices/{id}/wake` | Sends a magic packet to the device. |
| `GET /now` | Current draw: `{ "watts": 6.42, "source": "piPmic", "includesPeripherals": false, "measuredAt": "..." }`. |
| `GET /energy?range=day\|week\|month\|year` | Energy series, total kWh and cost. |
| `GET /energy/settings` | Tariff, currency and the watts used by the estimate. |
| `PUT /energy/settings` | Replaces them. |

## Restart and shut down

- The body must be `{ "confirm": true }`; `{}` or `false` is a `400`, a missing or non-JSON body
  a `415`/`422`. This protects against a stray request or a click that was not meant.
- The answer (`202 Accepted`) is sent first. The action runs a moment later (about one second) in a
  background task, so the HTTP response gets out before the machine goes down, and a client that
  disconnects cannot cancel it.
- Only one action can be pending. While a restart or shutdown is on its way, a new one gets `409`.
  If the action fails (for example `systemctl` is missing), the pending flag is cleared and the
  failure is logged, so the user can try again.
- The commands are `systemctl reboot` and `systemctl poweroff`, run as a separate program with
  separate arguments, `LC_ALL=C`, a timeout and kill on drop.

## Schedule

One schedule at most. Shape of `GET` / `PUT`:

```json
{ "enabled": true, "action": "restart", "repeat": "weekly", "weekday": "sunday", "time": "04:00" }
```

- `action`: `restart` or `shutdown`. `repeat`: `daily` or `weekly`. `weekday` is required for
  `weekly` and ignored for `daily`. `time` is `HH:MM`, 24 hours, in the server's local time.
- `GET` adds `nextRun` (RFC 3339 UTC, `null` when disabled) and `utcOffset` (seconds east of UTC used
  for the computation).
- The server's local time is the machine's own time zone (the one the Settings feature applies). Its
  offset from UTC is read when needed, so a time zone change is followed within a minute.
- Next-run rule (pure function): take "now" in local time; the candidate is today at `time`; if it is
  not strictly after now, move to the next day; for weekly, move forward until the weekday matches.
  The local result is converted back to UTC with the offset of "now". Across a daylight-saving change
  the run can be one hour off for that one day; the background task re-reads the offset at least once
  a minute, which corrects it before the run in almost every case.
- The background task wakes at the next run or after at most one minute, whichever is first, and
  re-reads the schedule each time. It keeps the run it is waiting for across those wake-ups, so a
  slow read never steps over it, and fires only once the wall clock has reached it (a clock set back
  while waiting keeps it waiting). A run noticed more than five minutes late (suspend, clock jump) is
  skipped. Right before firing it checks that the stored schedule still points at that same moment,
  so a schedule disabled at the last second does not fire.
- If the UTC offset cannot be read, the screen shows the schedule computed in UTC, but the
  background task does not run anything: an action never fires at a guessed local time.
- Boot loop guard: a scheduled action never fires during the first ten minutes after LarOS starts.
  A Raspberry Pi without a real-time clock battery can boot with a clock a few minutes behind and
  would otherwise restart again and again at the scheduled minute.
- If a manual action is already pending, the scheduled one is skipped and logged.

## Wake-on-LAN

- Device name: 1 to 64 characters, no control characters, trimmed.
- MAC address: six hex pairs separated by `:` or `-` (or none). Stored and shown as uppercase with
  `:`. All-zero, broadcast and multicast addresses are rejected (a network card's own address is
  always unicast). The same MAC cannot be saved twice (`409`).
- Magic packet: six `0xFF` bytes followed by the MAC repeated sixteen times (102 bytes), sent over
  UDP to the limited broadcast address `255.255.255.255`, port 9. It leaves through the interface of
  the default route; machines on other subnets are not reached.
- Waking answers `204` once the packet is sent. There is no way to know if the target woke up.

## Energy

### Where the reading comes from
Chosen once at start by a probe, in this order:

1. **Raspberry Pi 5 PMIC** (`source: "piPmic"`): `vcgencmd pmic_read_adc` prints the current (`_A`)
   and voltage (`_V`) of each power rail. Each rail with both values contributes `V × A`; the sum is the
   board's draw. It does **not** include what USB devices draw (disks, adapters) nor the losses of the
   power supply, so the wall reading is higher.
2. **Intel/AMD RAPL** (`source: "rapl"`): the `energy_uj` counters under `/sys/class/powercap` for the
   top-level package domains (`intel-rapl:N`, not their sub-zones). Power is the counter delta divided
   by the elapsed time. A counter that wraps around is corrected with `max_energy_range_uj`. It covers
   the CPU package (and memory on some machines), not disks, fans or the power supply.
3. **Estimate** (`source: "estimate"`): `idle + (max − idle) × cpu_busy`, where `cpu_busy` (0..1)
   comes from `/proc/stat` and `idle`/`max` are the configurable watts.

`includesPeripherals` is `false` for every source today, so the UI can say the figure is a floor.

### Sampling and storage
- A background task samples every 10 seconds. Each sample adds `watts × elapsed` (elapsed capped at
  30 seconds, so a suspended machine or a stalled task does not invent energy) to the minute bucket
  of the current hour, kept in memory.
- When the hour changes, the finished hour's total in Wh is added to `power_energy_hourly` (keyed by
  the hour's start in Unix seconds, UTC). On shutdown (SIGINT, or the SIGTERM systemd sends on stop,
  reboot and poweroff) the partial hour is written too; writes add to an existing row, so a restart
  in the middle of an hour keeps both parts.
- A failed write keeps the hour in memory and retries on the next hour.
- Rows older than 400 days are deleted after each hourly write.
- The in-memory hour and the database are read under the same lock, so a query never counts an hour
  twice nor misses one while it is being written.

### Series
`GET /energy?range=` answers:

```json
{ "range": "week", "points": [{ "start": "2026-12-04T03:00:00Z", "kwh": 0.152 }],
  "totalKwh": 1.03, "cost": 0.82, "currency": "BRL", "tariffPerKwh": 0.8,
  "source": "piPmic", "includesPeripherals": false, "utcOffset": -10800 }
```

`utcOffset` is the offset (seconds east of UTC) the days and months were cut at. The UI labels
points in that calendar, not the browser's, so a bucket that starts at a server-local midnight is
named after that server-local day or month.

| Range | Points |
|---|---|
| `day` | 24 hourly points, the last one is the current hour |
| `week` | 7 daily points (local days), the last one is today |
| `month` | 30 daily points |
| `year` | 12 monthly points (local calendar months), the last one is this month |

The current, unfinished hour is included. Days and months follow local midnight; when that falls
inside a UTC hour (offsets such as UTC+05:30), the hour is split between both sides in proportion to
the minutes on each, as if used evenly. Cost is `totalKwh × tariff` with the tariff saved now
(changing the tariff re-prices the past) and is rounded to cents.

### Settings
`{ "tariffPerKwh": 0.8, "currency": "BRL", "estimateIdleWatts": 4.0, "estimateMaxWatts": 12.0 }`

- Tariff: finite, from 0 to 100 per kWh. Default 0.80.
- Currency: three uppercase letters (ISO 4217 shape). Default `BRL`.
- Estimate watts: finite, 0 to 2000, idle not above max. Defaults 4 W and 12 W (a Raspberry Pi 5).

## Storage
- `power_schedule`: a single row (id 1) with the schedule.
- `power_wol_devices`: id, name, MAC (unique), creation time.
- `power_energy_settings`: a single row (id 1).
- `power_energy_hourly`: hour start (primary key) and Wh.

## Edge cases
- `GET /now` answers `503` until the first sample is taken (a second or two after start).
- If the probed source fails later (for example `vcgencmd` stops answering), the sample is skipped
  and logged; the hour simply gets less energy.
- With no saved settings row, the defaults apply.
- Clock going backwards: elapsed time is clamped to zero; the hour bucket changes and the old one is
  stored like a finished hour.
