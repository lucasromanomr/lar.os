import type { ContainerDto } from "@/api/apps";
import { Badge, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { containerStatusDetails, containerTone } from "./containerStatus";
import { portLabel } from "./status";
import styles from "./Installed.module.css";

/** Containers LarOS did not install, shown read-only so nothing on the server stays hidden. */
export function OtherContainers({ containers }: { containers: readonly ContainerDto[] }) {
  return (
    <div className={styles.pane}>
      <p className={styles.muted}>{t("installed.otherHint")}</p>
      <ListGroup>
        {containers.map((c) => (
          <ListRow
            key={c.id}
            title={c.name}
            subtitle={[c.image, portLabel(c), ...containerStatusDetails(c)].filter(Boolean).join(" · ")}
            trailing={<Badge tone={containerTone(c.state)} dot>{t(`installed.container.${c.state}`)}</Badge>}
          />
        ))}
      </ListGroup>
    </div>
  );
}
