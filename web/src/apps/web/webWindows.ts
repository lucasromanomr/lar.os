// Installed apps' pages opened inside a LarOS window: which page each `web:<appId>` window
// shows, and whether the page lets itself be framed (asked of the server, remembered a minute).
import { appsApi } from "@/api/apps";
import type { AppFramingDto } from "@/api/generated/AppFramingDto";
import { requestOpenApp } from "../openRequests";

/** What a page window shows. */
export type WebTarget = { appId: string; name: string; url: string; icon: string | null };

const PREFIX = "web:";
const FRESH_MS = 60_000;
const targets = new Map<string, WebTarget>();
const framings = new Map<string, { at: number; value: Promise<AppFramingDto>; known?: AppFramingDto }>();

/** The window id of app `appId`'s page. */
export const webWindowId = (appId: string) => `${PREFIX}${appId}`;

/** The page window `id` shows, if it is one that was opened in this visit. */
export function webTarget(id: string): WebTarget | undefined {
  return id.startsWith(PREFIX) ? targets.get(id) : undefined;
}

/** Asks the server once a minute at most; a failed check counts as "unreachable" (try the window). */
export function checkFraming(appId: string, now = Date.now()): Promise<AppFramingDto> {
  const cached = framings.get(appId);
  if (cached && now - cached.at < FRESH_MS) return cached.value;
  const entry: { at: number; value: Promise<AppFramingDto>; known?: AppFramingDto } = { at: now, value: Promise.resolve("unreachable") };
  entry.value = appsApi.framing(appId).then(
    ({ framing }) => (entry.known = framing),
    () => (entry.known = "unreachable"),
  );
  framings.set(appId, entry);
  return entry.value;
}

/** The answer already in hand, so a menu can decide without waiting (and keep the click's popup rights). */
export function knownFraming(appId: string): AppFramingDto | undefined {
  return framings.get(appId)?.known;
}

/** An `http:` page inside an `https:` LarOS is blocked by the browser as mixed content. */
export function mixedContent(url: string, pageProtocol = location.protocol): boolean {
  return pageProtocol === "https:" && url.startsWith("http:");
}

/** Opens `url` in a new browser tab. */
export function openInTab(url: string): void {
  window.open(url, "_blank", "noopener,noreferrer");
}

/**
 * Opens the app's page in a LarOS window, or in a new tab when the page is known to refuse
 * frames or would be mixed content. The window itself handles an answer that comes later.
 */
export function openInWindow(app: { id: string; name: string; icon: string | null }, url: string): void {
  if (mixedContent(url) || knownFraming(app.id) === "blocked") return openInTab(url);
  void checkFraming(app.id);
  targets.set(webWindowId(app.id), { appId: app.id, name: app.name, url, icon: app.icon });
  requestOpenApp(webWindowId(app.id));
}

/** Forgets every page and answer; for tests. */
export function resetWebWindows(): void {
  targets.clear();
  framings.clear();
}
