import type { MouseEvent } from "react";
import type { AppDto } from "@/api/apps";
import type { Link } from "@/api/links";
import { openBrowserWindow, webAddress } from "@/apps/web/destinations";
import { openInTab, openShortcutWindow } from "@/apps/web/webWindows";
import { currentAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { explainPublicApp } from "@/lib/PublicAppNotice";
import { appAddress, serverAddresses, serverUrl } from "@/lib/serverUrl/serverAddresses";
import { hostKey, isServerHost } from "@/lib/serverUrl/resolveServerUrl";
import { linkOpening, type Opening } from "./linkOpening";
import { linkIconSrc } from "./linkVisual";

type Target = { url: string; app?: AppDto } | { blocked: true; app?: AppDto };

function targetFor(link: Link): Target | undefined {
  const url = webAddress(link.url);
  if (!url) return undefined;
  const overview = currentAppsOverview();
  if (!overview?.throughTunnel) {
    const address = serverUrl(link.url);
    return webAddress(address) ? { url: address } : undefined;
  }
  const published = overview.apps.find((app) => app.publicHost === url.hostname);
  if (published) return { url: `https://${url.hostname}${url.pathname}${url.search}${url.hash}`, app: published };
  const here = hostKey(url.hostname) === hostKey(location.hostname);
  if (!here && !isServerHost(url.hostname, serverAddresses())) return { url: link.url };
  if (here && !url.port && url.protocol === location.protocol) return { url: link.url };
  const port = Number(url.port || (url.protocol === "https:" ? 443 : 80));
  const matches = overview.apps.filter((app) => app.webPort === port && `${app.webScheme}:` === url.protocol);
  const app = matches.length === 1 ? matches[0] : undefined;
  const publicUrl = app?.publicHost && appAddress({ ...app, webPath: `${url.pathname}${url.search}${url.hash}` });
  if (!publicUrl || !app) return app ? { blocked: true, app } : { blocked: true };
  return { url: publicUrl, app };
}

/** The destination safe to expose as a native link or copy to the clipboard. */
export function linkAddress(link: Link): string | undefined {
  const target = targetFor(link);
  return target && "url" in target ? target.url : undefined;
}

/** Resolve an app shortcut with the same public address as its Open action. */
export function openLink(link: Link, mode: Opening = linkOpening(link)): void {
  const target = targetFor(link);
  if (!target) return;
  if ("blocked" in target) return explainPublicApp(target.app);
  const { url, app } = target;
  if (mode === "window" && app?.publicAccess === "automaticTab") return openInTab(url);
  if (mode === "window") openShortcutWindow(link.id, link.title, url, linkIconSrc(link), app ? {
    appId: app.id, publicFrame: app.publicAccess === "automatic" ? "automatic" : "publication",
  } : undefined);
  else if (mode === "browser") openBrowserWindow(url);
  else openInTab(url);
}

/** Keep native tab gestures whenever a safe address is available. */
export function followLink(event: MouseEvent<HTMLAnchorElement>, link: Link): void {
  if (event.defaultPrevented) return;
  if (!linkAddress(link)) {
    event.preventDefault();
    if (event.button === 0) openLink(link);
    return;
  }
  if (event.button !== 0 || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const mode = linkOpening(link);
  if (mode === "tab") return;
  event.preventDefault();
  openLink(link, mode);
}
