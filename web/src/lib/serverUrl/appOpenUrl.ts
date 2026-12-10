// Where an installed app opens: its own port on the host the page uses, or, when the page came
// through a public name of the gateway (a Cloudflare publication), the app's published name,
// because a tunnel carries only that name and none of the server's ports.

import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { RouteDto } from "@/api/generated/RouteDto";
import { appUrl } from "@/lib/appUrl";
import { type CurrentPage, type ServerAddresses, hostKey, isServerHost } from "./resolveServerUrl";

/** The gateway's routes and public names, read only when the page uses a name the server does not know. */
export type GatewayView = { readonly routes: readonly RouteDto[]; readonly publications: readonly PublicationDto[] };

/** What an app needs to be opened. */
export type OpenableApp = {
  readonly id: string;
  /** Scheme the app's catalog entry gives for its own port. */
  readonly webScheme: "http" | "https";
  readonly webPort: number | null;
  readonly webPath: string;
};

/**
 * Whether the page's host may be a gateway publication: not an IP literal, and none of the
 * server's own names (those reach every port directly, the MagicDNS name included).
 */
export function needsGatewayView(hostname: string, server: ServerAddresses | null): boolean {
  const key = hostKey(hostname);
  const ipLiteral = key.includes(":") || /^\d+\.\d+\.\d+\.\d+$/.test(key);
  return key !== "" && !ipLiteral && !isServerHost(key, server);
}

/** The public name of one of the app's enabled routes, when the page itself came through a publication. */
function publishedName(app: OpenableApp, current: CurrentPage, gateway: GatewayView | null): string | null {
  if (!gateway) return null;
  const here = hostKey(current.hostname);
  if (!gateway.publications.some((p) => hostKey(p.hostname) === here)) return null;
  const routes = new Set(gateway.routes.filter((r) => r.appId === app.id && r.enabled).map((r) => r.id));
  return gateway.publications.find((p) => p.routeId !== null && routes.has(p.routeId))?.hostname ?? null;
}

/**
 * The address that opens `app`, or `null` when it has no web page. Through the gateway the page's
 * own scheme is kept (the tunnel serves HTTPS); otherwise the app opens on its own port with the
 * scheme its catalog entry gives (plain HTTP unless the app serves HTTPS itself).
 */
export function appOpenUrl(app: OpenableApp, current: CurrentPage, gateway: GatewayView | null): string | null {
  if (app.webPort === null) return null;
  const published = publishedName(app, current, gateway);
  if (published === null) return appUrl(app.webScheme, app.webPort, app.webPath, current.hostname);
  const path = app.webPath.startsWith("/") ? app.webPath : `/${app.webPath}`;
  return `${current.protocol}//${published}${path}`;
}
