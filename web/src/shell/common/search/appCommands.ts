// Installed apps and link shortcuts in the global search: open an app, and quick actions on it
// (restart, start or stop, logs, settings) named after it, so "restart jelly" finds one row.

import type { AppDto } from "@/api/apps";
import type { Link } from "@/api/links";
import type { openAppSettings } from "@/apps/installed/openAppSettings";
import { primaryAction } from "@/apps/installed/status";
import { Box, FileText, Link2, Play, RotateCw, Settings, Square } from "@/design/icons";
import { t } from "@/i18n";
import { type JobsByApp, activeJob, pendingInstalls, phaseKey } from "@/lib/appJobs/jobs";
import { serverUrl } from "@/lib/serverUrl/serverAddresses";
import { hostOf, toneFor } from "../links/linkVisual";
import type { Command } from "./commands";

/** What app commands do; the shell passes the real calls, tests pass spies. */
export type AppActions = {
  open: (app: AppDto) => void;
  act: (app: AppDto, action: "start" | "stop" | "restart") => void;
  settings: typeof openAppSettings;
};

/** Open first for every app, then each app's actions, so an app's name ranks its page first. */
export function installedCommands(apps: readonly AppDto[], actions: AppActions, jobs: JobsByApp = new Map()): Command[] {
  const opens = apps.map<Command>((app) => {
    const job = activeJob(jobs, app.id);
    return {
      id: `installed:${app.id}`,
      kind: "installed",
      title: app.name,
      keywords: [app.id],
      icon: Box,
      tone: "graphite",
      src: app.icon,
      job,
      subtitle: job ? t(phaseKey(job.phase)) : t(`presence.${app.presence}`),
      run: () => job ? actions.settings(app.id, "joblog") : actions.open(app),
    };
  });
  const installing = pendingInstalls(jobs, apps).map<Command>((job) => ({
    id: `installed:${job.appId}`, kind: "installed", title: job.appName, keywords: [job.appId],
    icon: Box, tone: "graphite", src: job.appIcon, job, subtitle: t(phaseKey(job.phase)),
    run: () => actions.settings(job.appId, "joblog"),
  }));
  return [...opens, ...installing, ...apps.flatMap((app) => activeJob(jobs, app.id) ? [] : appActionCommands(app, actions))];
}

function appActionCommands(app: AppDto, actions: AppActions): Command[] {
  const base = { kind: "action" as const, keywords: [app.id], src: null };
  const main = primaryAction(app.status);
  const list: Command[] = [];
  if (app.status !== "missing") {
    list.push({ ...base, id: `restart:${app.id}`, title: t("palette.app.restart", { app: app.name }), icon: RotateCw, tone: "orange", run: () => actions.act(app, "restart") });
  }
  if (main) {
    list.push({
      ...base,
      id: `${main}:${app.id}`,
      title: t(main === "start" ? "palette.app.start" : "palette.app.stop", { app: app.name }),
      icon: main === "start" ? Play : Square,
      tone: main === "start" ? "green" : "red",
      run: () => actions.act(app, main),
    });
  }
  list.push(
    { ...base, id: `logs:${app.id}`, title: t("palette.app.logs", { app: app.name }), icon: FileText, tone: "graphite", run: () => actions.settings(app.id, "logs") },
    { ...base, id: `settings:${app.id}`, title: t("palette.app.settings", { app: app.name }), icon: Settings, tone: "graphite", run: () => actions.settings(app.id, "general") },
  );
  return list;
}

/** One command per link shortcut; it opens the address in a new tab, like the tile. */
export function linkCommands(links: readonly Link[]): Command[] {
  return links.map((link) => ({
    id: `link:${link.id}`,
    kind: "link",
    title: link.title,
    subtitle: hostOf(link.url),
    keywords: [hostOf(link.url)],
    icon: Link2,
    tone: toneFor(link.url),
    src: link.icon === "image" ? link.iconUrl : null,
    run: () => void window.open(serverUrl(link.url), "_blank", "noopener,noreferrer"),
  }));
}
