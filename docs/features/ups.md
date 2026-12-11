# UPS (no-break)

## Goal

A Raspberry Pi on an SD card or SSD does not like losing power mid-write. With a UPS plugged in over USB, LarOS knows when the mains fail, says so, and powers the server off cleanly before the battery runs out. When the power comes back, it says that too.

## Behaviour

- **Settings › Energy › UPS** shows the UPS's model, whether it runs on mains or on battery, the charge, the estimated time left and the load (whatever the model reports).
- LarOS reads the UPS through **NUT** (Network UPS Tools), an outside program: `upsc -l localhost` lists the UPS names and `upsc <name>@localhost` reads the first one.
- When NUT is not installed, or knows no UPS, the row offers **Set up** (or **Search again**). The setup:
  1. installs `nut-server` and `nut-client` with `apt-get` when `nut-scanner` is missing;
  2. runs `nut-scanner -U -q` and takes the first USB UPS (driver, port, vendor and product ids; values with anything but letters, digits and `-_./:` are refused);
  3. writes `/etc/nut/nut.conf` (`MODE=standalone`), `/etc/nut/ups.conf` (one `[lar]` section) and `/etc/nut/upsd.conf` (`LISTEN 127.0.0.1 3493`), copying any earlier file to `<name>.before-lar`;
  4. restarts the drivers (`nut-driver-enumerator`, `nut-driver.target`, both optional) and enables and restarts `nut-server`.
  A machine where NUT already lists a UPS is never changed: LarOS just reads it.
- A background loop looks every 10 seconds. On the first reading on battery it sends `ups_on_battery` (warning); when the mains return, `ups_back_online` (info). Both carry the charge.
- **Shut down on low battery** (on by default) with **Shut down at** 10–90 % (30 % by default): on battery, once the charge reaches the limit or the UPS raises its own low-battery flag, LarOS sends `ups_shutting_down` (critical, passes quiet hours) and powers the machine off through the power feature (the same path as Settings › Energy › Shut down). It happens once per power cut. A charge at or under the limit must show in two readings in a row (10 s apart), since some drivers report one odd charge during a self test; the UPS's own low-battery flag acts at once. If the power-off cannot start (another power action is running, `systemctl` failed), the next reading asks again without a new notice.
- Trial mode: the setup answers `trial_mode` (it installs packages and edits `/etc/nut`), and the watch loop does not run, so a trial never powers the host off.

## Rules and edge cases

- A UPS that reports no charge still triggers the shutdown through its low-battery flag.
- NUT not installed (`upsc` missing) is not an error for the loop; the screen shows *Not set up*. Codes for the screen: `ups_nut_missing`, `ups_not_found`, `ups_threshold_invalid` (params `min`, `max`).
- The setup can take minutes the first time (package download); the request waits for it.
- Shortcut: LarOS powers off by itself and does not configure `upsmon`, so the UPS is not told to cut its output after the shutdown; it turns off when its battery is empty and restarts the server when the mains return only if the machine powers on with the power (the Pi does).
- Not verified on the Pi yet: driver unit names differ between NUT releases, hence the optional restarts.

## API

| Route | Does |
|---|---|
| `GET /api/v1/ups` | `{ nut: "missing" | "noUps" | "ready", ups: { name, model, onBattery, lowBattery, charging, charge, runtimeSeconds, load } | null, settings: { shutdown, shutdownAt } }` |
| `PUT /api/v1/ups/settings` | `{ shutdown, shutdownAt }` |
| `POST /api/v1/ups/setup` | Installs and configures NUT; answers like `GET` |

## Code

- Domain: `crates/domain/src/ups/` (`UpsReading`, `UpsSettings`, `UpsWatch` turning readings into events).
- Application: `crates/application/src/ups/` (`GetUps`, `UpdateUpsSettings`, `SetUpUps`, `CheckUps`).
- Infrastructure: `crates/infrastructure/src/ups/` (`NutMonitor`, `NutSetup`, `nut_parse`, `SqliteUpsSettings`, table `ups_settings`).
- Server: `crates/server/src/ups_wiring.rs`. Web: `web/src/apps/settings/energy/ups/`.
