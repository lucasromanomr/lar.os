# Notifications (notifications)

## Goal
Tell the owner when something on the server needs attention, inside LarOS and outside it, without
having to keep a window open. It is also the port other features use to speak up:
disk health alerts and blocked sign-ins today; scheduled tasks, automations, backups and updates
later.

## What the owner sees
- A **bell** in the menu bar clock pill (desktop) and in the home screen header (iPhone, iPad).
  It carries the number of unread notifications. Tapping it opens the **center**: newest first,
  each with a level icon (info, warning, critical), a title, a short body and how long ago it
  happened. Tapping an item marks it read; the cross removes it. Items with a place to go show
  an "Open …" line, and tapping them also opens that place (see "Open actions" below); "Mark all read" and "Clear" act
  on the whole list. A link at the bottom opens the settings page.
- **Settings > Notifications** (admins only):
  - **Destinations**: up to 20 places notifications are also sent to. Each is Telegram (bot token
    + chat id), e-mail (an address) or a webhook (URL + format: generic JSON, Discord, Slack or
    ntfy). Each has a minimum level, an on/off switch, a "Test" button and a delete button.
  - **Mail server**: SMTP host, port, security (STARTTLS, TLS, none), sender address, user and
    password. The password is never sent back to the browser; leaving it empty on save keeps the
    saved one.
  - **Quiet hours**: a daily window (it may cross midnight) when info and warning notifications
    are kept in the center only. Critical ones are always sent.

Only admins see the bell and the page; members get nothing for now.

## Behaviour
- A feature reports an event through the domain port `Notifier` with a category (system, disks,
  apps, security, updates, backup, tasks), a level, a stable snake_case `code`, string `params`
  and an English `message` for logs. Reporting never fails the caller: delivery runs on its own
  task and failures only go to the log.
- Every event is stored (`notifications_entries`); the list keeps the newest 500 and prunes the
  rest in the same transaction.
- Then each enabled destination whose minimum level the event reaches gets it, unless quiet hours
  hold it. Quiet hours use the server's local time.
- The words come from the UI catalogs: `notifications.event.<camelCode>.title` and `.body` in
  `web/src/i18n/{en,pt-BR}.json`, embedded in the binary, with `{param}` filled in. Destinations
  get the text in the server's language setting; the center words each item in the browser's
  language from the same keys. An unknown code falls back to "LarOS: <message>".
- "Test" sends `notification_test` to that destination even when it is off, below its level or
  inside quiet hours, so it can be checked right away. A failed test answers 503
  `channel_test_failed` with the reason.
- Payloads: generic webhooks get JSON (`title`, `body`, `level`, `category`, `code`, `params`,
  `message`, `source: "LarOS"`); Discord `content` (clipped to 2000 characters); Slack `text`;
  ntfy a plain-text body with `Title`, `Priority` (3/4/5) and `Tags` as query parameters; Telegram
  `sendMessage` on `api.telegram.org`. Requests do not follow redirects and give up after 20 s.
- E-mail goes through `lettre` with rustls; the sender shows as "LarOS".

## Events today
| Code | Level | When |
|---|---|---|
| `app_job_installed`, `app_job_updated`, `app_job_rolled_back`, `app_job_removed`, `app_job_reconfigured` | info | An app job finishes successfully, including background installs |
| `app_job_failed` | warning | The app operation failed. Only the app name is shared. Open the job log for details. |

App job events carry `app` (the name shown) and `app_id` (used by the open action).
| `disk_health_warning` | warning | The disk monitor finds a disk with warnings (SMART) |
| `disk_health_failing` | critical | The disk monitor finds a failing disk |
| `sign_in_blocked` | warning | The fifth wrong password in a row blocks a network for 15 minutes |
| `sign_in_blocked_internet` | warning | Thirty wrong passwords from unknown internet networks within 15 minutes pause password sign-ins from all of them |
| `notification_test` | info | "Test" on a destination |

## Open actions
The center (and the banner that announces a new item) opens the place an event is about. The UI
picks it from the code alone, so the server stores nothing extra and outgoing messages do not
change. Events with nothing to open (a removed app, a reminder, a test, a blocked sign-in) have
no action.

| Codes | Opens |
|---|---|
| `app_job_*` except `app_job_removed` | Apps at that app (`app_id`); older events without it open Apps |
| `automation_app_down` | Apps at the app that stopped (`app`) |
| `automation_cpu_high`, `automation_memory_high`, `automation_temperature_high` | Monitor |
| `automation_disk_high`, `disk_health_*`, `home_space_high` (Users) | Settings › Storage / Users |
| `automation_failed`, `archive_*` | Settings › Automations |
| `backup_*` | Settings › Backups |
| `ddns_failed` | Settings › Remote access |
| `agent_approval_requested` | Settings › Agents & API |
| `ups_*` | Settings › Energy |
| `file_request_received` | Files at the inbox folder (`folder`) |

## Rules and edge cases
- Webhook URLs must be http or https without user info; e-mail addresses are checked; names are
  1–64 characters; Telegram tokens look like `<digits>:<secret>` and chat ids are numbers or
  `@channel`. Each broken rule has its own error code (`webhook_url_invalid`, `email_invalid`...).
- An e-mail destination with no mail server answers 409 `smtp_not_configured` on test.
- Webhook URLs and bot tokens are secrets: the API shows only the host (webhooks) or the chat id
  (Telegram), and they never reach the log, not even in a failed request's error.
- Each completed app job produces one event even with all browser windows closed. Progress stays on the live feed.
- A sign-in block is reported once, on the failure that starts it, not on every later attempt.

## API
All under `/api/v1/notifications`, admins only.

| Method and path | Use |
|---|---|
| `GET /?limit=50` | Newest items and the unread count |
| `POST /read`, `POST /{id}/read` | Mark all or one read |
| `DELETE /`, `DELETE /{id}` | Clear all or remove one |
| `GET /channels`, `POST /channels` | List or add destinations |
| `PATCH /channels/{id}`, `DELETE /channels/{id}` | Change (name, level, on/off) or remove |
| `POST /channels/{id}/test` | Send a test |
| `GET /delivery`, `PUT /delivery` | Mail server and quiet hours |

## Not yet
- Push to the browser (Web Push) and a live stream: the center polls every 30 s.
- Per-category choices per destination.
- Notifications for members about their own things.
