// Saved addresses that point at this server (a link imported with the LAN IP, say) are opened
// through the address the browser is using right now, so they also work over Tailscale, a
// MagicDNS name, `<name>.local` or any other name. Addresses of other machines stay untouched.

/** What the server answers to, from `GET /api/v1/system/addresses`. */
export type ServerAddresses = { readonly names: readonly string[]; readonly ips: readonly string[] };

/** The page's own address: `location.protocol` ("https:") and `location.hostname`. */
export type CurrentPage = { readonly protocol: string; readonly hostname: string };

// scheme, optional user info, host (bracketed IPv6 or a plain name), then port, path, query...
const URL_PARTS = /^([a-z][a-z0-9+.-]*:\/\/)([^@/?#]*@)?(\[[^\]]*\]|[^:/?#]*)(.*)$/i;

/** A host as it appears in a URL or `location.hostname`, made comparable: lower case, no IPv6 brackets, no trailing dot. */
export function hostKey(host: string): string {
  const bare = host.trim().toLowerCase().replace(/^\[(.*)\]$/, "$1").replace(/\.$/, "");
  if (!bare.includes(":")) return bare;
  // IPv6 has many spellings ("FD7A:0::1" and "fd7a::1"); the URL parser writes the short one.
  try {
    return new URL(`http://[${bare}]/`).hostname.slice(1, -1);
  } catch {
    return bare;
  }
}

/** True for `localhost` and loopback IPs: a link saved that way can only mean this server. */
function isLoopback(key: string): boolean {
  return key === "localhost" || key.endsWith(".localhost") || key === "::1" || /^127\.\d+\.\d+\.\d+$/.test(key);
}

/** Whether `host` is one of this server's own names or addresses. */
export function isServerHost(host: string, server: ServerAddresses | null): boolean {
  const key = hostKey(host);
  if (!key) return false;
  if (isLoopback(key)) return true;
  if (!server) return false;
  return server.names.some((name) => hostKey(name) === key) || server.ips.some((ip) => hostKey(ip) === key);
}

/** `hostname` written for a URL: an IPv6 address gets its brackets. */
export function urlHost(hostname: string): string {
  return hostname.includes(":") && !hostname.startsWith("[") ? `[${hostname}]` : hostname;
}

/**
 * The address to open for a saved `url`: when its host is this server, the same URL with only
 * the host swapped for the one the page uses (scheme, port, path, query and fragment kept);
 * otherwise `url` as is. Anything that does not look like `scheme://host...` is left alone.
 */
export function resolveServerUrl(url: string, server: ServerAddresses | null, current: CurrentPage): string {
  const parts = URL_PARTS.exec(url);
  if (!parts || !current.hostname) return url;
  const [, scheme = "", userInfo = "", host = "", rest = ""] = parts;
  if (!isServerHost(host, server)) return url;
  return `${scheme}${userInfo}${urlHost(current.hostname)}${rest}`;
}
