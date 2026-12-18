import type { MouseEvent } from "react";
import type { Link } from "@/api/links";
import { openBrowserWindow, webAddress } from "@/apps/web/destinations";
import { openInTab, openShortcutWindow } from "@/apps/web/webWindows";
import { serverUrl } from "@/lib/serverUrl/serverAddresses";
import { linkOpening, type Opening } from "./linkOpening";
import { linkIconSrc } from "./linkVisual";

export function linkAddress(link: Link): string | undefined {
  const url = serverUrl(link.url);
  return webAddress(url) ? url : undefined;
}

/** Resolve server aliases on activation, using a single entry point for every shortcut surface. */
export function openLink(link: Link, mode: Opening = linkOpening(link)): void {
  const url = linkAddress(link);
  if (!url) return;
  if (mode === "window") openShortcutWindow(link.id, link.title, url, linkIconSrc(link));
  else if (mode === "browser") openBrowserWindow(url);
  else openInTab(url);
}

/** Preserve native anchors, modifier keys, middle clicks and browser context actions. */
export function followLink(event: MouseEvent<HTMLAnchorElement>, link: Link): void {
  if (event.defaultPrevented || event.button !== 0 || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const mode = linkOpening(link);
  if (mode === "tab") return;
  event.preventDefault();
  openLink(link, mode);
}
