import { Boxes, Container } from "@/design/icons";
import type { AppsOverviewDto } from "@/api/apps";
import { AppIcon, EmptyState, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { pendingInstalls } from "@/lib/appJobs/jobs";
import { JobIcon } from "@/lib/appJobs/PresenceIcon";
import { InstallRow } from "./InstallRow";
import { AppTrailing } from "./InstalledSidebar";
import { AppMenuArea, type AppMenuContext } from "./menu/AppMenuArea";
import styles from "./Installed.module.css";

type Props = { overview: AppsOverviewDto; menu: AppMenuContext; onOpen: (id: string) => void; onOther: () => void };

/**
 * Every app with its state and its context menu, then the loose containers. The phone's first
 * screen, and what shows when no app is installed (the loose containers stay reachable).
 */
export function AppList({ overview, menu, onOpen, onOther }: Props) {
  const pending = pendingInstalls(menu.jobs, overview.apps);
  return (
    <div className={`${styles.pane} ${styles.back}`}>
      {overview.apps.length === 0 && pending.length === 0 ? (
        <EmptyState icon={Boxes} title={t("installed.empty")} description={t("installed.emptyHint")} />
      ) : (
        <ListGroup title={t("installed.apps")}>
          {pending.map((job) => <InstallRow key={job.id} job={job} />)}
          {overview.apps.map((app, i) => (
            <AppMenuArea key={app.id} app={app} menu={menu} index={i}>
              <ListRow
                leading={<JobIcon job={menu.jobs.get(app.id)}><AppIcon icon={Boxes} tone="indigo" size={30} src={app.icon} /></JobIcon>}
                title={app.name}
                trailing={<AppTrailing app={app} updates={menu.updates} jobs={menu.jobs} full />}
                onClick={() => onOpen(app.id)}
              />
            </AppMenuArea>
          ))}
        </ListGroup>
      )}
      {overview.otherContainers.length > 0 && (
        <ListGroup title={t("installed.more")}>
          <ListRow leading={<AppIcon icon={Container} tone="graphite" size={30} />} title={t("installed.other")} trailing={overview.otherContainers.length} onClick={onOther} />
        </ListGroup>
      )}
    </div>
  );
}
