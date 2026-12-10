// Pure helpers for link shortcuts: what the user typed becomes an address, and every
// address gets a stable icon colour.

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
  let hash = 0;
  for (const char of hostOf(url).toLowerCase()) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return TONES[hash % TONES.length] ?? "blue";
}
