import { HeartPulse, TriangleAlert } from "@/design/icons";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import { AppIcon, Button, ListRow } from "@/design";
import { locale, t } from "@/i18n";
import { formatCelsius } from "@/lib/format";
import { issueKey } from "./diskLogic";
import { formatCount } from "./format";
import styles from "./Storage.module.css";

export type HealthRowProps = {
  disk: PhysicalDiskDto;
  checking: boolean;
  onCheck: () => void;
};

function details(disk: PhysicalDiskDto): string {
  const health = disk.health;
  if (!health) return t("settings.storage.health.pending");
  const parts = [
    health.temperatureCelsius !== null ? formatCelsius(health.temperatureCelsius, locale) : null,
    health.powerOnHours !== null ? t("settings.storage.health.hours", { n: formatCount(health.powerOnHours) }) : null,
  ].filter((p) => p !== null);
  return parts.length ? parts.join(" · ") : t("settings.storage.health.noDetails");
}

/** Temperature, power-on hours, a "Check now" button and one line per health issue. */
export function HealthRow({ disk, checking, onCheck }: HealthRowProps) {
  return (
    <>
      <ListRow
        leading={<AppIcon icon={HeartPulse} tone="pink" size={30} />}
        title={t("settings.storage.health")}
        subtitle={details(disk)}
        trailing={<Button size="sm" onClick={onCheck} disabled={checking}>{checking ? t("settings.storage.checking") : t("settings.storage.checkNow")}</Button>}
      />
      {disk.health?.issues.map((issue) => (
        <ListRow key={issue.code}
          leading={<TriangleAlert className={styles.issueIcon} data-severity={issue.severity} aria-hidden="true" />}
          title={<span className={styles.issue}>{t(issueKey(issue.code))}</span>}
          trailing={issue.name ?? (issue.value !== null ? formatCount(issue.value) : undefined)} />
      ))}
    </>
  );
}
