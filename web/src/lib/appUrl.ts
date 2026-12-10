/**
 * Address of an app's web page on this server: the scheme its catalog entry gives (`http` unless
 * it says `https`), the same host name the UI was opened with, the app's own port and its path
 * with exactly one leading `/`. `null` when the app has no web page.
 */
export function appUrl(scheme: "http" | "https", webPort: number | null, webPath: string, hostname: string): string | null {
  if (webPort === null) return null;
  const path = `/${webPath.replace(/^\/+/, "")}`;
  const host = hostname.includes(":") && !hostname.startsWith("[") ? `[${hostname}]` : hostname;
  return `${scheme}://${host}:${webPort}${path}`;
}
