import { Boxes, Container } from "lucide-react";
import type { AppsOverviewDto } from "@/api/apps";
import { AppIcon, Badge, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { statusKey, statusTone } from "./status";
import styles from "./Installed.module.css";

/** Phone first screen: every app with its state, then the loose containers. */
export function AppList({ overview, onOpen, onOther }: { overview: AppsOverviewDto; onOpen: (id: string) => void; onOther: () => void }) {
  return (
    <div className={styles.pane}>
      <ListGroup title={t("installed.apps")}>
        {overview.apps.map((app) => (
          <ListRow
            key={app.id}
            leading={<AppIcon icon={Boxes} tone="indigo" size={30} src={app.icon ?? undefined} />}
            title={app.name}
            trailing={<Badge tone={statusTone(app.status)} dot>{t(statusKey(app.status))}</Badge>}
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
