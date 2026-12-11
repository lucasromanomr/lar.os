// Where a page window loads the app from. LarOS first asks the server for a frame listener
// (it serves the app with LarOS allowed to frame it, on LarOS's own scheme); when there is
// none or it doesn't answer, the app's own address is used if the browser can frame it.
import { appsApi } from "@/api/apps";
import { checkFraming, mixedContent } from "./framing";

/** A page window either frames `src` or can only offer a new tab. */
export type PageSource = { kind: "frame"; src: string } | { kind: "tab" };

type PageLocation = Pick<Location, "protocol" | "hostname">;

const FRESH_MS = 60_000;
const CHECK_PATH = "/.lar/frame-check";
const CHECK_TIMEOUT_MS = 4_000;
type Entry = { at: number; value: Promise<PageSource>; known?: PageSource };
const sources = new Map<string, Entry>();

/**
 * The address of `url` on the frame listener `port`: same host and scheme as LarOS's page,
 * same path. `null` for an app on another host (or an IPv6 literal, which can't be framed there).
 */
export function proxiedUrl(url: string, port: number, page: PageLocation = location): string | null {
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    return null;
  }
  if (parsed.hostname !== page.hostname || page.hostname.startsWith("[")) return null;
  return `${page.protocol}//${page.hostname}:${port}${parsed.pathname}${parsed.search}${parsed.hash}`;
}

/** The frame listener's address for the app, once it answers; `null` otherwise. */
async function viaListener(appId: string, url: string, page: PageLocation): Promise<string | null> {
  try {
    const { port } = await appsApi.frame(appId, page.protocol === "https:");
    const src = port === null ? null : proxiedUrl(url, port, page);
    if (src === null || port === null) return null;
    const check = `${page.protocol}//${page.hostname}:${port}${CHECK_PATH}`;
    const res = await fetch(check, { mode: "cors", cache: "no-store", signal: AbortSignal.timeout(CHECK_TIMEOUT_MS) });
    return res.status === 204 ? src : null;
  } catch {
    return null;
  }
}

async function resolve(appId: string, url: string, page: PageLocation): Promise<PageSource> {
  const src = await viaListener(appId, url, page);
  if (src) return { kind: "frame", src };
  if (mixedContent(url, page.protocol)) return { kind: "tab" };
  const framing = await checkFraming(appId);
  return framing === "blocked" || framing === "noPage" ? { kind: "tab" } : { kind: "frame", src: url };
}

/** Where to load app `appId`'s page `url` from; asked of the server once a minute at most. */
export function pageSource(appId: string, url: string, now = Date.now(), page: PageLocation = location): Promise<PageSource> {
  const cached = sources.get(appId);
  if (cached && now - cached.at < FRESH_MS) return cached.value;
  const entry: Entry = { at: now, value: Promise.resolve({ kind: "tab" }) };
  entry.value = resolve(appId, url, page).then((source) => (entry.known = source));
  sources.set(appId, entry);
  return entry.value;
}

/** The answer already in hand, so a menu can decide without waiting (and keep the click's popup rights). */
export function knownSource(appId: string): PageSource | undefined {
  return sources.get(appId)?.known;
}

/** Forgets every answer; for tests. */
export function resetPageSources(): void {
  sources.clear();
}
