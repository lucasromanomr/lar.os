// Every app the shell can open, in launcher order. Adding an app: create
// `apps/<id>/manifest.ts` and add one line here.

import { about } from "./about/manifest";
import { files } from "./files/manifest";
import { installed } from "./installed/manifest";
import { monitor } from "./monitor/manifest";
import { settings } from "./settings/manifest";
import { store } from "./store/manifest";
import { terminal } from "./terminal/manifest";
import type { AppManifest } from "./types";

export const APPS: readonly AppManifest[] = [store, installed, files, terminal, monitor, settings, about];

const byId = new Map(APPS.map((app) => [app.id, app]));

export function findApp(id: string): AppManifest | undefined {
  return byId.get(id);
}
