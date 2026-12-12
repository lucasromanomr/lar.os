// Live web windows. Only an installed app has an appId. A shortcut keeps its own window
// and URL even when it points at the same service as an app or another shortcut.
import { requestOpenApp } from "../openRequests";
import { webAddress } from "./destinations";
import { resetFramings } from "./framing";
import { pageSource, resetPageSources } from "./pageSource";

export type WebTarget = { appId?: string; name: string; url: string; icon: string | null };

const targets = new Map<string, WebTarget>();
const listeners = new Set<() => void>();

export const webWindowId = (appId: string) => `web:${appId}`;
export const shortcutWindowId = (id: number) => `web:link:${id}`;

export function webTarget(id: string): WebTarget | undefined {
  return targets.get(id);
}

export function subscribeWindows(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function show(id: string, target: WebTarget): void {
  const previous = targets.get(id);
  if (!previous || previous.url !== target.url || previous.name !== target.name || previous.icon !== target.icon) {
    targets.set(id, target);
    for (const notify of listeners) notify();
  }
  requestOpenApp(id);
}

export function openInTab(url: string): void {
  if (webAddress(url)) window.open(url, "_blank", "noopener,noreferrer");
}

/** An explicit window always opens, including a known refusal with browser alternatives. */
export function openInWindow(app: { id: string; name: string; icon: string | null }, url: string): void {
  const address = webAddress(url);
  if (!address) return;
  if (address.origin !== location.origin) void pageSource(app.id, url);
  show(webWindowId(app.id), { appId: app.id, name: app.name, url, icon: app.icon });
}

export function openShortcutWindow(id: number, name: string, url: string, icon: string | null): void {
  if (webAddress(url)) show(shortcutWindowId(id), { name, url, icon });
}

/** A retry should not revive a URL from the previous account. */
export function resetWebWindows(): void {
  targets.clear();
  resetPageSources();
  resetFramings();
  for (const notify of listeners) notify();
}
