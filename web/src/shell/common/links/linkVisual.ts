// Pure helpers for link shortcuts: what the user typed becomes an address, and every
// address gets a stable icon colour.

import type { Link } from "@/api/links";
import type { Tone } from "@/design";

/** Colours a link tile can take; a host always maps to the same one. */
const TONES: readonly Tone[] = ["blue", "indigo", "purple", "pink", "red", "orange", "yellow", "green", "teal", "cyan"];

/**
 * Adds `https://` when the user typed a bare host ("router.local", "192.168.1.1:8080"), so the
 * common case needs no scheme. Anything with a scheme is left for the server to judge.
 */
export function normalizeUrl(input: string): string {
  const value = input.trim();
  // "localhost:3000" looks like a scheme to a naive check; a host with a port is not one.
  const hostWithPort = /^[^/:?#]+:\d+(?:[/?#]|$)/.test(value);
  if (!value || (!hostWithPort && /^[a-z][a-z0-9+.-]*:/i.test(value))) return value;
  return `https://${value}`;
}

/** The host shown under a title ("router.local:8080"), without a leading "www.". */
export function hostOf(url: string): string {
  const afterScheme = url.replace(/^[a-z][a-z0-9+.-]*:\/\//i, "");
  const host = afterScheme.split(/[/?#]/)[0] ?? "";
  return host.replace(/^www\./i, "");
}

/** A tone picked from the host, so two links to one site share a colour. */
export function toneFor(url: string): Tone {
  return TONES[hashOf(hostOf(url).toLowerCase()) % TONES.length] ?? "blue";
}

/** What a link tile shows: the site's own icon, a plain coloured tile or a chosen picture. */
export type LinkIconKind = "favicon" | "glyph" | "image";

/** A small stable hash of `text`. */
function hashOf(text: string): number {
  let h = 0;
  for (const char of text) h = (h * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return h;
}

/**
 * Where the tile's picture comes from (the server fetches it), or null for a plain tile. The
 * address carries a version, so the browser's one-day cache never shows an old picture.
 */
export function linkIconSrc(link: Pick<Link, "id" | "url" | "icon" | "iconUrl">): string | null {
  if (link.icon === "glyph") return null;
  return `/api/v1/links/${link.id}/icon?v=${hashOf(`${link.url} ${link.icon} ${link.iconUrl ?? ""}`).toString(36)}`;
}

/** The picture a link being edited would show, or null for a plain tile or nothing to fetch yet. */
export function linkPreviewSrc(url: string, icon: LinkIconKind, iconUrl: string): string | null {
  if (icon === "glyph" || !url || (icon === "image" && !iconUrl)) return null;
  const query = new URLSearchParams({ url, icon });
  if (icon === "image") query.set("iconUrl", iconUrl);
  return `/api/v1/links/icon-preview?${query.toString()}`;
}
