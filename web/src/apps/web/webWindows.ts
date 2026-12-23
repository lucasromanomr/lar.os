import type { AppDto } from "@/api/apps";
// Live web windows. Only an installed app has an appId. A shortcut keeps its own window
// and URL even when it points at the same service as an app or another shortcut.
import { requestOpenApp } from "../openRequests";
import { shortcutWindowId, webWindowId } from "./windowIds";
import { resetAddressBars } from "./addressBar";
import { webAddress } from "./destinations";
import { resetFramings } from "./framing";
import { type PublicFrame, pageSource, resetPageSources } from "./pageSource";

export type WebTarget = { appId?: string; name: string; url: string; icon: string | null; publicFrame?: PublicFrame };

const targets = new Map<string, WebTarget>();
const listeners = new Set<() => void>();

export { shortcutWindowId, webWindowId } from "./windowIds";

export function webTarget(id: string): WebTarget | undefined {
  return targets.get(id);
}

export function subscribeWindows(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function show(id: string, target: WebTarget): void {
  const previous = targets.get(id);
  if (!previous || previous.url !== target.url || previous.name !== target.name || previous.icon !== target.icon || previous.publicFrame !== target.publicFrame || previous.appId !== target.appId) {
    targets.set(id, target);
    for (const notify of listeners) notify();
  }
  requestOpenApp(id);
}

export function openInTab(url: string): void {
  if (webAddress(url)) window.open(url, "_blank", "noopener,noreferrer");
}

/** An explicit window always opens, including a known refusal with browser alternatives. */
export function openInWindow(app: { id: string; name: string; icon: string | null; publicHost?: string | null; publicAccess?: AppDto["publicAccess"] }, url: string): void {
  const address = webAddress(url);
  if (!address) return;
  if (app.publicAccess === "automaticTab") return openInTab(url);
  const publicFrame = app.publicHost ? (app.publicAccess === "automatic" ? "automatic" : "publication") : undefined;
  if (address.origin !== location.origin) void pageSource(app.id, url, undefined, location, publicFrame);
  show(webWindowId(app.id), { appId: app.id, name: app.name, url, icon: app.icon, ...(publicFrame && { publicFrame }) });
}

export function openShortcutWindow(id: number, name: string, url: string, icon: string | null, app?: { appId: string; publicFrame: PublicFrame }): void {
  if (webAddress(url)) show(shortcutWindowId(id), { name, url, icon, ...app });
}

/** A retry should not revive a URL from the previous account. */
export function resetWebWindows(): void {
  targets.clear();
  resetAddressBars();
  resetPageSources();
  resetFramings();
  for (const notify of listeners) notify();
}
