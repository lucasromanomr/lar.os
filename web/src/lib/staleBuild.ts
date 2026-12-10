// After the server is updated, a page that stayed open (an installed app on iPhone keeps
// running for days) still asks for the old build's code files, which are gone. Vite reports
// that as `vite:preloadError`; the page then reloads once to pick up the new build, and
// reopens the app that was starting.

const KEY = "lar.staleReloadAt";
/** The app being opened, so the reload can open it again (`/?open=<id>`). */
let opening: { id: string; at: number } | null = null;
/** An app that was opened longer ago than this is not what failed to load. */
const OPENING_MS = 5_000;

/** Notes that `id` is starting, so a reload for a stale build reopens it. */
export function noteOpening(id: string): void {
  opening = { id, at: Date.now() };
}

/** Where the reload goes: the app that was opening, or the same page. */
export function reloadTarget(now: number): string | null {
  return opening && now - opening.at < OPENING_MS ? `/?open=${encodeURIComponent(opening.id)}` : null;
}
/** No second automatic reload within this window, so a real outage cannot loop. */
const QUIET_MS = 30_000;

/** True when a reload now would not repeat one made in the last `QUIET_MS`. */
export function mayReload(last: string | null, now: number): boolean {
  const at = Number(last);
  return !Number.isFinite(at) || now - at > QUIET_MS;
}

/** True for the error each browser throws when a lazily loaded code file cannot be fetched. */
export function isStaleChunkError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : String(error);
  return /Importing a module script failed|Failed to fetch dynamically imported module|error loading dynamically imported module|Unable to preload CSS/i.test(message);
}

/** Reloads (into the app that was opening) unless that was just tried; true when it reloads. */
function reload(win: Window): boolean {
  try {
    if (!mayReload(win.sessionStorage.getItem(KEY), Date.now())) return false;
    win.sessionStorage.setItem(KEY, String(Date.now()));
  } catch {
    return false;
  }
  const target = reloadTarget(Date.now());
  if (target) win.location.replace(target);
  else win.location.reload();
  return true;
}

/** For an app that failed to render: reloads once when the cause is a missing code file. */
export function recoverFromStaleBuild(error: unknown, win: Window = window): void {
  if (isStaleChunkError(error)) reload(win);
}

/** Reloads the page once when Vite reports a code file of an older build missing. */
export function reloadOnStaleBuild(win: Window = window): void {
  win.addEventListener("vite:preloadError", (event) => {
    if (reload(win)) event.preventDefault();
  });
}
