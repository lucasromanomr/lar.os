// Every app the shell can open, in launcher order. Adding an app: create
// `apps/<id>/manifest.ts` and add one line here.

import { isAdmin } from "@/auth/currentUser";
import { t } from "@/i18n";
import { about } from "./about/manifest";
import { files } from "./files/manifest";
import { installed } from "./installed/manifest";
import { monitor } from "./monitor/manifest";
import { settings } from "./settings/manifest";
import { store } from "./store/manifest";
import { terminal } from "./terminal/manifest";
import { vms } from "./vms/manifest";
import type { AppManifest } from "./types";
import { webManifest } from "./web/webManifest";

export const APPS: readonly AppManifest[] = [store, installed, files, terminal, monitor, vms, settings, about];

const byId = new Map(APPS.map((app) => [app.id, app]));

/** The system apps the signed-in user may open, in launcher order. */
export function visibleApps(): AppManifest[] {
  return APPS.filter((app) => !app.adminOnly || isAdmin());
}

/** A system app the user may open, or the window of an installed app's page (`web:<appId>`, see `openInWindow`). */
export function findApp(id: string): AppManifest | undefined {
  const app = byId.get(id);
  if (app) return !app.adminOnly || isAdmin() ? app : undefined;
  return webManifest(id);
}

/** The name the shell shows for the app. */
export function appTitle(app: AppManifest): string {
  return app.title ?? t(app.titleKey);
}
