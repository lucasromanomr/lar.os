# First-run wizard

## Goal
Right after the owner account is created, walk the person through the few choices that make the server feel like theirs, without blocking them.

## Steps
1. **Language**: English or Português. Saved on the server and as this browser's preference; changing it reloads the page and comes back to the next step.
2. **Server**: display name (1 to 63 characters) and time zone. The time zone list comes from the browser (`Intl.supportedValuesOf`), and the device's own zone is preselected when the server still has the default `UTC`.
3. **Appearance**: the same controls as Settings > Appearance (theme and accent).
4. **Done**: open Files to add files, open the Store to find a first app, or open
   Settings > Backups to recover an existing backup. **Start using LarOS** opens
   the shell directly.

## Rules
- The wizard opens only after `setup` (creating the first account), never after a normal sign-in.
- The current step is kept in `sessionStorage` (`lar.welcome.step`), so a reload (for example after the language change) resumes it. Finishing or skipping clears it.
- Every step can be skipped, and Back returns to the previous one. Nothing in the wizard is required: the server already has working defaults.
- Saves are partial `PATCH /api/v1/settings` calls. On the server step a failure shows a translated message and keeps the person on the step; an `invalid` answer points at the field.
- The language and appearance saves are best effort on purpose: both already apply to this browser, and a server that cannot be reached must not trap a new owner in the wizard. They can be changed later in Settings.
- Works on phone, tablet and desktop: the card never grows past the visible height and its body scrolls.

## Later
Disk, remote access and two-factor steps are part of plan item L8.

## Trial mode

When `GET /api/v1/system/summary` reports `trial: true` (`LAR_TRIAL=1`, LarOS installed next to Home io), the machine's clock belongs to Home io. The server step then shows the server's current time zone read-only, with a line saying why, and saves only the name. Settings > General shows the zone the same way. If the server still answers `403 trial_mode`, the message says it is disabled in trial mode instead of blaming the connection.
