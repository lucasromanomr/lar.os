import type { AppDto } from "@/api/apps";

/** Web content can come from the catalog as well as saved shortcuts. Validate both paths. */
export function webAddress(url: string): URL | null {
  if (!/^https?:\/\//i.test(url) || url.includes("\\")) return null;
  try {
    const parsed = new URL(url);
    return (parsed.protocol === "http:" || parsed.protocol === "https:") && !parsed.username && !parsed.password ? parsed : null;
  } catch {
    return null;
  }
}

type Candidate = Pick<AppDto, "id" | "webScheme" | "webPort" | "presence" | "status">;

/** Only one live, local HTTP service may claim a shortcut. Published hosts are not aliases here. */
export function matchingApp(url: URL, apps: readonly Candidate[], page: Pick<Location, "hostname" | "origin"> = location): string | null {
  if (url.protocol !== "http:" || url.hostname !== page.hostname || url.origin === page.origin || url.username || url.password) return null;
  const port = Number(url.port || "80");
  const matches = apps.filter((a) => a.webScheme === "http" && a.webPort === port &&
    (a.status === "running" || a.status === "partial") && (a.presence === "running" || a.presence === "partial"));
  return matches.length === 1 ? matches[0]?.id ?? null : null;
}

/** Keep the browser's popup permission by calling this synchronously on a user gesture.
 * With noopener a successful open can also return null. Never retry automatically. */
export function openBrowserWindow(url: string): void {
  if (!webAddress(url)) return;
  window.open(url, "_blank", "popup,noopener,noreferrer,width=1100,height=720");
}
