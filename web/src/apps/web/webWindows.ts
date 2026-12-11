// Installed apps' pages opened inside a LarOS window: which page each `web:<appId>` window
// shows. Where the window loads it from is decided in `pageSource.ts`.
import { requestOpenApp } from "../openRequests";
import { resetFramings } from "./framing";
import { knownSource, pageSource, resetPageSources } from "./pageSource";

/** What a page window shows. */
export type WebTarget = { appId: string; name: string; url: string; icon: string | null };

const PREFIX = "web:";
const targets = new Map<string, WebTarget>();

/** The window id of app `appId`'s page. */
export const webWindowId = (appId: string) => `${PREFIX}${appId}`;

/** The page window `id` shows, if it is one that was opened in this visit. */
export function webTarget(id: string): WebTarget | undefined {
  return id.startsWith(PREFIX) ? targets.get(id) : undefined;
}

/** Opens `url` in a new browser tab. */
export function openInTab(url: string): void {
  window.open(url, "_blank", "noopener,noreferrer");
}

/**
 * Opens the app's page in a LarOS window, or straight in a new tab when it is already known
 * that no window can show it. The window itself handles an answer that comes later.
 */
export function openInWindow(app: { id: string; name: string; icon: string | null }, url: string): void {
  if (knownSource(app.id)?.kind === "tab") return openInTab(url);
  void pageSource(app.id, url);
  targets.set(webWindowId(app.id), { appId: app.id, name: app.name, url, icon: app.icon });
  requestOpenApp(webWindowId(app.id));
}

/** Forgets every page and answer; for tests. */
export function resetWebWindows(): void {
  targets.clear();
  resetPageSources();
  resetFramings();
}
