// Where a page window loads the app from. LarOS first asks the server for a frame listener
// (it serves the app with LarOS allowed to frame it, on LarOS's own scheme); when there is
// none or it doesn't answer, the app's own address is used if the browser can frame it.
import { appsApi } from "@/api/apps";
import { webAddress } from "./destinations";
import { checkFraming, forgetFraming, mixedContent } from "./framing";

/** A page window either frames `src` or can only offer a new tab. */
export type PageSource = { kind: "frame"; src: string } | { kind: "tab" };

/** A public route never uses the local frame listener. */
export type PublicFrame = "automatic" | "publication";

type PageLocation = Pick<Location, "protocol" | "hostname">;

const FRESH_MS = 60_000;
const CHECK_PATH = "/.lar/frame-check";
const CHECK_TIMEOUT_MS = 4_000;
type Entry = { url: string; publicFrame?: PublicFrame; at: number; value: Promise<PageSource>; known?: PageSource };
const sources = new Map<string, Entry>();

function localHttp(url: string, page: PageLocation): URL | null {
  const parsed = webAddress(url);
  return parsed?.protocol === "http:" && parsed.hostname === page.hostname && !page.hostname.startsWith("[") ? parsed : null;
}

/**
 * The address of `url` on the frame listener `port`: same host and scheme as LarOS's page,
 * same path. `null` for an app on another host (or an IPv6 literal, which can't be framed there).
 */
export function proxiedUrl(url: string, port: number, page: PageLocation = location): string | null {
  const parsed = localHttp(url, page);
  if (!parsed) return null;
  return `${page.protocol}//${page.hostname}:${port}${parsed.pathname}${parsed.search}${parsed.hash}`;
}

/** The frame listener's address for the app, once it answers; `null` otherwise. */
async function viaListener(appId: string, url: string, page: PageLocation): Promise<string | null> {
  try {
    if (!localHttp(url, page)) return null;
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

async function resolve(appId: string, url: string, page: PageLocation, publicFrame?: PublicFrame): Promise<PageSource> {
  if (publicFrame) {
    if (webAddress(url)?.protocol !== "https:") return { kind: "tab" };
    if (publicFrame === "automatic") return { kind: "frame", src: url };
    return await checkFraming(appId, Date.now(), url) === "allowed" ? { kind: "frame", src: url } : { kind: "tab" };
  }
  const src = await viaListener(appId, url, page);
  if (src) return { kind: "frame", src };
  if (mixedContent(url, page.protocol)) return { kind: "tab" };
  const framing = await checkFraming(appId, Date.now(), url);
  return framing === "blocked" || framing === "noPage" ? { kind: "tab" } : { kind: "frame", src: url };
}

/** Where to load app `appId`'s page `url` from; asked of the server once a minute at most. */
export function pageSource(appId: string, url: string, now = Date.now(), page: PageLocation = location, publicFrame?: PublicFrame): Promise<PageSource> {
  const cached = sources.get(appId);
  if (cached?.url === url && cached.publicFrame === publicFrame && now - cached.at < FRESH_MS) return cached.value;
  const entry: Entry = { url, ...(publicFrame && { publicFrame }), at: now, value: Promise.resolve({ kind: "tab" }) };
  entry.value = resolve(appId, url, page, publicFrame).then((source) => (entry.known = source));
  sources.set(appId, entry);
  return entry.value;
}

/** Never show another shortcut's path, even when both use one app listener. */
export function knownSource(appId: string, url: string, now = Date.now(), publicFrame?: PublicFrame): PageSource | undefined {
  const entry = sources.get(appId);
  return entry?.url === url && entry.publicFrame === publicFrame && now - entry.at < FRESH_MS ? entry.known : undefined;
}

/** Retry a failed check on demand. */
export function retryPageSource(appId: string): void {
  sources.delete(appId);
  forgetFraming(appId);
}

/** Forgets every answer; for tests. */
export function resetPageSources(): void {
  sources.clear();
}
