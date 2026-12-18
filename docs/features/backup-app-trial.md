# Open a backed-up Memos database in isolation

An administrator can open Settings → Backups, choose a plan, then choose
**Test opening Memos** from a full Memos copy. Confirm to run a one-off
rehearsal. The dialog and notification center report the result. It is safe
to close the dialog during a test. The existing monthly integrity and sample
restore checks keep their own results and never start application code.

## Scope and limits

- The first supported recipe is Memos from the LarOS selection with its
  default SQLite storage. A pass means Memos reached its local health page
  using a temporary database restored from this copy. It does not test
  attachments, individual notes, sign-in, external databases or other apps.
- The administrator needs the local Docker CLI and daemon, enforceable
  memory, swap, CPU and process limits, the pinned image for Memos 26.11.3
  and at least 384 MiB available memory. With insufficient resources, a
  missing image or unsupported isolation, the test is skipped. It never
  downloads an image or weakens isolation to make a test pass.
- Only the database and its optional write-ahead log are streamed. Their
  combined limit is 64 MiB, checked before extraction and again while
  copying. Temporary files live in memory. Deleting the container discards
  them. No restored file is executed, extracted onto a host path or copied
  to the installed app. The running app stays up.
- The command is fixed by LarOS. Compose files, settings, tags, scripts and
  credentials in the backup are ignored. A read-only container runs without
  root, capabilities, host mounts, network access, published ports or
  persistent logs. The HTTP probe runs inside its network namespace.
  The process budget is 256 MiB RAM without swap, half a CPU and 80 tasks.
  The data and temporary directories are bounded tmpfs mounts of 96 and 8 MiB.
  A 90-second deadline covers preflight, extraction and startup. Cleanup
  uses a separate deadline. An independent 120-second watchdog exits and
  Docker auto-removes the container even if the server stops abruptly.

## API and verification

POST `/api/v1/backups/plans/{id}/snapshots/{snapshot}/test-app` accepts the
exact ID returned by the plan's snapshot list. It shares the backup lock.
Success returns 204. Stable error codes distinguish unsupported copies,
skipped checks, unreadable data and startup failures. Notifications identify
the plan and copy without including logs, paths, secrets or database content.

The test runner pins
`neosmemo/memos@sha256:544d36b5f2a0747addb16e320bd601fddf626e29d71ddcbd371c3443c2636274`.
When updating it, verify the multi-platform digest, entry point, data path and
health endpoint with a disposable database before changing the pin. Test an
incompatible database that passes restic verification, confirm a functional
failure, and check no container survives the deadline. A daemon without
cgroup controls must report a skip before any data is extracted.
