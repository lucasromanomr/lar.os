import { appUrl } from "@/lib/appUrl";
import type { AppDto } from "@/api/apps";
import type { CurrentPage } from "./resolveServerUrl";

/** The app data needed to open its page from the current origin. */
export type OpenableApp = Pick<AppDto, "id" | "webScheme" | "webPort" | "webPath" | "publicAccess"> & {
  readonly publicHost?: string | null;
};

/** Use the server's public name on the tunnel and keep direct ports on the LAN and tailnet. */
export function appOpenUrl(app: OpenableApp, current: CurrentPage): string | null {
  if (app.publicHost) {
    const path = app.webPath.startsWith("/") ? app.webPath : `/${app.webPath}`;
    return `https://${app.publicHost}${path}`;
  }
  if (app.publicAccess || app.webPort === null) return null;
  return appUrl(app.webScheme, app.webPort, app.webPath, current.hostname);
}
