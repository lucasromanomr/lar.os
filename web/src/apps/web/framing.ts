// Whether an app's own page lets LarOS frame it (asked of the server, remembered a minute),
// and whether the browser would block it as mixed content.
import { appsApi } from "@/api/apps";
import type { AppFramingDto } from "@/api/generated/AppFramingDto";

const FRESH_MS = 60_000;
type Entry = { url: string; at: number; value: Promise<AppFramingDto> };
const framings = new Map<string, Entry>();

/** Asks the server once a minute at most; a failed check counts as "unreachable" (try the window). */
export function checkFraming(appId: string, now = Date.now(), url = ""): Promise<AppFramingDto> {
  const cached = framings.get(appId);
  if (cached?.url === url && now - cached.at < FRESH_MS) return cached.value;
  const value = appsApi.framing(appId).then(
    ({ framing }) => framing,
    (): AppFramingDto => "unreachable",
  );
  framings.set(appId, { url, at: now, value });
  return value;
}

/** An `http:` page inside an `https:` LarOS is blocked by the browser as mixed content. */
export function mixedContent(url: string, pageProtocol = location.protocol): boolean {
  return pageProtocol === "https:" && /^http:/i.test(url);
}

export function forgetFraming(appId: string): void {
  framings.delete(appId);
}

/** Forgets every answer; for tests. */
export function resetFramings(): void {
  framings.clear();
}
