/**
 * Address of an app's web page on this server: same host name the UI was opened with, the
 * app's own port and path. `null` when the app has no web page.
 *
 * Always `http://`: on its own port the app serves plain HTTP (LarOS's HTTPS listener and
 * certificates cover only LarOS and the gateway), so copying the page's `https:` would break
 * it. Through the gateway the page's scheme is kept instead (see `serverUrl/appOpenUrl.ts`).
 */
export function appUrl(webPort: number | null, webPath: string, hostname: string): string | null {
  if (webPort === null) return null;
  const path = webPath.startsWith("/") ? webPath : `/${webPath}`;
  const host = hostname.includes(":") && !hostname.startsWith("[") ? `[${hostname}]` : hostname;
  return `http://${host}:${webPort}${path}`;
}
