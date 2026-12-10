/**
 * Address of an app's web page on this server: same host name the UI was opened with, the
 * app's own port and path. `null` when the app has no web page.
 */
export function appUrl(webPort: number | null, webPath: string, hostname: string): string | null {
  if (webPort === null) return null;
  const path = webPath.startsWith("/") ? webPath : `/${webPath}`;
  const host = hostname.includes(":") && !hostname.startsWith("[") ? `[${hostname}]` : hostname;
  return `http://${host}:${webPort}${path}`;
}
