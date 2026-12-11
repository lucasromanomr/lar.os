# Automations (automations)

## Goal
Let the owner tell the server "when this happens, do that" without a script: restart an app every
night, get told when the CPU stays hot or a disk fills up, restart an app when it stops. Covers
benchmark items L21 (scheduled tasks) and D8 ("when, then" automations). CasaOS and umbrelOS have
neither; ZimaOS and Cosmos offer cron-like jobs that need a command line.

## What the owner sees
**Settings > Automations** (admins only) lists every automation with its rule in words
("Every day at 04:00 → restart Immich"), how the last run went ("Last run 5 hours ago" or
"Failed 2 minutes ago: …" in red), a **Run Now** button, an on/off switch and a delete button.
**Add Automation** asks for a name, then:

- **When**
  - *At a time of day*: a time and a day set (every day, Monday to Friday, Saturday and Sunday).
  - *Every few hours*: 1 to 168 hours.
  - *A reading stays high*: CPU, memory, temperature or the fullest disk, a limit (1–100 %, or
    20–110 °C for temperature) and how many minutes it has to stay above it (1–60).
  - *An app stops*: one installed app.
- **Then**: notify me, or restart, start or stop one installed app.

## Behaviour
- A background task checks once a minute. It reads the clock (in the server's time zone), one
  metrics sample from a probe of its own (so CPU is the average of the minute) and the status of
  every app, then asks a pure `Watch` which automations are due and runs them one after another.
- *At a time of day* is due during its minute or the one after (a check can slip a little), on a
  chosen day, and not again within three minutes of its last run. 00:00 on Tuesday is one minute
  after 23:59 on Monday, so a time just before midnight counts for the day it was.
- *Every few hours* counts from the last recorded run, or from the first check after the server
  started or the automation was created.
- *A reading stays high* fires once the reading has been above the limit for the chosen minutes,
  and fires again only after the reading drops below the limit. Without a temperature sensor a
  temperature rule never fires.
- *An app stops* fires when an app that was running at the previous check is stopped, restarting,
  partly running or missing. Docker not answering is not "stopped".
- Disabled automations keep being watched without firing, so turning one on does not fire on old
  news (a stretch over the limit that started while it was off).
- What the watch remembers lives in memory; after a restart readings and apps are watched afresh.
- **Run Now** runs the action at once, even when the automation is off, and is recorded like a
  scheduled run.
- Actions:
  - *Notify me* sends a notification (category "tasks") through the notification center and every
    destination that wants it: info for time-based rules, warning for readings and apps. The text
    names the automation and what fired it (`automation_reminder`, `automation_cpu_high`,
    `automation_memory_high`, `automation_temperature_high`, `automation_disk_high`,
    `automation_app_down`).
  - *Restart/start/stop* goes through the apps feature's own use case. A failure is recorded on the
    automation and sent as a warning notification (`automation_failed`).
- Up to 50 automations. Apps named in a rule must be installed when it is saved
  (`automation_app_unknown`); one removed later makes the action fail and say so.

## Storage
`automations_rules`: name, trigger and action as short text (`daily:240:127`, `every:6`,
`above:cpu:90:5`, `app_down:immich`; `notify`, `restart:immich`), on/off, and the time and error of
the last run. A row a newer version wrote and this one can't read is skipped.

## API
All under `/api/v1/automations`, admins only.

| Method and path | Use |
|---|---|
| `GET /` | Every automation |
| `POST /` | Create one (`{ name, trigger: { kind, ... }, action: { kind, app? } }`), switched on; 201 |
| `PATCH /{id}` | Rename or switch on/off |
| `DELETE /{id}` | Delete |
| `POST /{id}/run` | Run now; a failed action is answered 200 with `error` set |

Trigger kinds: `daily` (`minute` since local midnight, `days` bits Monday = 1 ... Sunday = 64),
`every` (`hours`), `above` (`metric`, `limit`, `minutes`), `appDown` (`app`). Broken rules answer
400 with `automation_days_invalid`, `automation_time_invalid`, `automation_period_invalid`,
`automation_limit_invalid`, `automation_minutes_invalid`, `automation_metric_invalid`,
`automation_name_invalid` or `automation_app_unknown`; the 51st automation answers 409
`automation_limit`.

## Not yet
- Editing a rule (delete and add again for now).
- More triggers (backup finished, update available, sign-in blocked) and actions (run a backup,
  clean Docker space, send a webhook).
