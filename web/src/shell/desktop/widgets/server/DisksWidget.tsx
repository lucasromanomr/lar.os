import { HardDrive } from "@/design/icons";
import { disksApi } from "@/api/disks";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import { locale, t } from "@/i18n";
import { formatBytes, formatCelsius } from "@/lib/format";
import type { WidgetSize } from "../../../handheld/home/widgetModel";
import { Widget } from "../Widget";
import { healthMood, hottest, worstHealth } from "./serverWidgets";
import { usePolled } from "./usePolled";
import styles from "./Server.module.css";

const ROWS: Record<WidgetSize, number> = { small: 0, wide: 3, large: 8 };

function Row({ disk }: { disk: PhysicalDiskDto }) {
  const status = disk.health?.status ?? "unknown";
  const temp = disk.health?.temperatureCelsius ?? null;
  return (
    <li className={styles.row}>
      <span className={styles.dot} data-mood={healthMood(status)} />
      <span className={styles.rowName}>{disk.model ?? disk.name}</span>
      <span className={styles.rowValue}>
        {formatBytes(disk.sizeBytes, locale)}
        {temp === null ? "" : ` · ${formatCelsius(temp, locale)}`}
      </span>
    </li>
  );
}

/** Health of every physical disk (from SMART), the hottest temperature and, with room, each disk. */
export function DisksWidget({ size }: { size: WidgetSize }) {
  const { data } = usePolled("disks", disksApi.list, 60_000);
  const disks = data?.disks ?? [];
  const worst = worstHealth(disks);
  const temp = hottest(disks);
  return (
    <Widget icon={HardDrive} tone="teal" title={t("widgets.disks")}>
      {data && (
        <div className={styles.stack}>
          <p className={`${styles.headline} ${styles.status}`}>
            <span className={styles.dot} data-mood={healthMood(worst)} />
            {t(`settings.storage.status.${worst}`)}
          </p>
          <p className={styles.footnote}>
            {t("widgets.disks.count", { n: disks.length })}
            {temp === null ? "" : ` · ${formatCelsius(temp, locale)}`}
          </p>
        </div>
      )}
      {ROWS[size] > 0 && disks.length > 0 && <ul className={`${styles.rows} ${styles.bottom}`}>{disks.slice(0, ROWS[size]).map((disk) => <Row key={disk.name} disk={disk} />)}</ul>}
      {!data && <p className={styles.big}>—</p>}
    </Widget>
  );
}
