import { Code, Download, ExternalLink, FileText, Play, RotateCw, Settings, Square, Trash2 } from "@/design/icons";
import { type ReactNode, useState } from "react";
import { jobsApi, type AppUpdateDto } from "@/api/appJobs";
import { appsApi, type AppDto } from "@/api/apps";
import { ContextMenuArea, type MenuItem } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { activeJob, type JobsByApp } from "@/lib/appJobs/jobs";
import { queuedJob } from "@/lib/appJobs/queued";
import { appUrl } from "@/lib/appUrl";
import { RemoveDialog } from "../manage/RemoveDialog";
import { openAppSettings } from "../openAppSettings";
import { appMenuEntries, type AppMenuAction, type AppMenuState } from "./appMenu";
import { LongPress } from "./LongPress";

/** What every app's menu in a list shares. */
export type AppMenuContext = {
  updates: readonly AppUpdateDto[];
  jobs: JobsByApp;
  dockerAvailable: boolean;
  /** Something changed (an action finished): reload the list. */
  onChanged: () => void;
  /** An action failed; the window shows why. */
  onFailed: () => void;
};

type Props = {
  app: AppDto;
  menu: AppMenuContext;
  /** Position in its list: items appear one after the other. */
  index: number;
  children: ReactNode;
};

const ICONS: Partial<Record<MessageKey, ReactNode>> = {
  "installed.open": <ExternalLink aria-hidden="true" />,
  "installed.start": <Play aria-hidden="true" />,
  "installed.stop": <Square aria-hidden="true" />,
  "installed.restart": <RotateCw aria-hidden="true" />,
  "installed.menu.settings": <Settings aria-hidden="true" />,
  "installed.menu.compose": <Code aria-hidden="true" />,
  "installed.logs": <FileText aria-hidden="true" />,
  "installed.updateBadge": <Download aria-hidden="true" />,
  "installed.menu.uninstall": <Trash2 aria-hidden="true" />,
};

/** An app of the Apps list with its context menu: right-click, a touch hold or Shift+F10. */
export function AppMenuArea({ app, menu, index, children }: Props) {
  const [removing, setRemoving] = useState(false);
  const { onChanged, onFailed } = menu;
  const url = appUrl(app.webPort, app.webPath, location.hostname);
  const state: AppMenuState = {
    url,
    updatable: menu.updates.some((u) => u.appId === app.id),
    locked: !menu.dockerAvailable || activeJob(menu.jobs, app.id) !== undefined,
  };

  const run = (action: AppMenuAction) => {
    switch (action.kind) {
      case "open":
        if (url) window.open(url, "_blank", "noopener");
        return;
      case "lifecycle":
        appsApi.act(app.id, action.action).then(onChanged, onFailed);
        return;
      case "settings":
        openAppSettings(app.id, action.section);
        return;
      case "update":
        jobsApi.update(app.id).then((ticket) => noteStarted(queuedJob(ticket, "update")), onFailed);
        return;
      case "remove":
        setRemoving(true);
    }
  };

  const items: MenuItem[] = appMenuEntries(app, state).map((entry) =>
    entry === "separator"
      ? { kind: "separator" }
      : { label: t(entry.key), icon: ICONS[entry.key], disabled: entry.disabled, danger: entry.danger, onSelect: () => run(entry.action) },
  );

  return (
    <>
      <ContextMenuArea items={items}>
        <LongPress index={index}>{children}</LongPress>
      </ContextMenuArea>
      <RemoveDialog app={app} open={removing} onOpenChange={setRemoving} />
    </>
  );
}
