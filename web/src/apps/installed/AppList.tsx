import { Boxes, Container } from "@/design/icons";
import type { AppUpdateDto } from "@/api/appJobs";
import type { AppsOverviewDto } from "@/api/apps";
import { AppIcon, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { AppTrailing } from "./InstalledSidebar";
import styles from "./Installed.module.css";

type Props = { overview: AppsOverviewDto; updates: readonly AppUpdateDto[]; onOpen: (id: string) => void; onOther: () => void };

/** Phone first screen: every app with its state, then the loose containers. */
export function AppList({ overview, updates, onOpen, onOther }: Props) {
  return (
    <div className={styles.pane}>
      <ListGroup title={t("installed.apps")}>
        {overview.apps.map((app) => (
          <ListRow
            key={app.id}
            leading={<AppIcon icon={Boxes} tone="indigo" size={30} src={app.icon ?? undefined} />}
            title={app.name}
            trailing={<AppTrailing app={app} updates={updates} full />}
            onClick={() => onOpen(app.id)}
          />
        ))}
      </ListGroup>
      {overview.otherContainers.length > 0 && (
        <ListGroup title={t("installed.more")}>
          <ListRow leading={<AppIcon icon={Container} tone="graphite" size={30} />} title={t("installed.other")} trailing={overview.otherContainers.length} onClick={onOther} />
        </ListGroup>
      )}
    </div>
  );
}
