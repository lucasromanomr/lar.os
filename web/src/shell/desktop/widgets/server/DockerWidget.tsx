import { Container } from "@/design/icons";
import { dockerSpaceApi } from "@/api/dockerSpace";
import type { DockerSpaceDto } from "@/api/generated/DockerSpaceDto";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import type { WidgetSize } from "../../../handheld/home/widgetModel";
import { Widget } from "../Widget";
import { usePolled } from "./usePolled";
import styles from "./Server.module.css";

const CATEGORIES = ["images", "containers", "volumes", "buildCache"] as const;

/** Every byte Docker holds on disk, all categories together. */
export function dockerTotal(space: DockerSpaceDto): number {
  return CATEGORIES.reduce((sum, key) => sum + space[key].sizeBytes, 0);
}

/** Docker's disk use and how much a cleanup could free; with room, each category. */
export function DockerWidget({ size }: { size: WidgetSize }) {
  const { data } = usePolled("docker-space", dockerSpaceApi.usage, 10 * 60_000);
  return (
    <Widget icon={Container} tone="blue" title={t("widgets.docker")}>
      {data ? (
        <div className={size === "wide" ? styles.split : styles.column}>
          {size !== "small" && (
            <ul className={styles.rows}>
              {CATEGORIES.map((key) => (
                <li key={key} className={styles.row}>
                  <span className={styles.dot} data-mood={data[key].reclaimableBytes > 0 ? "busy" : "ok"} />
                  <span className={styles.rowName}>{t(`settings.docker.legend.${key}`)}</span>
                  <span className={styles.rowValue}>{formatBytes(data[key].sizeBytes, locale)}</span>
                </li>
              ))}
            </ul>
          )}
          <div className={`${styles.stack} ${styles.bottom}`}>
            <p className={styles.headline}>{formatBytes(dockerTotal(data), locale)}</p>
            <p className={styles.footnote}>{t("widgets.docker.free", { size: formatBytes(data.reclaimableBytes, locale) })}</p>
          </div>
        </div>
      ) : (
        <p className={styles.big}>—</p>
      )}
    </Widget>
  );
}
