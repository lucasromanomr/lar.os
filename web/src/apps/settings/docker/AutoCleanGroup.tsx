import { CalendarClock } from "@/design/icons";
import { AppIcon, ListGroup, ListRow, Toggle } from "@/design";
import type { AutoCleanDto } from "@/api/generated/AutoCleanDto";
import { t } from "@/i18n";
import { formatDateTime } from "../storage/format";

export type AutoCleanGroupProps = {
  auto: AutoCleanDto | null;
  busy: boolean;
  onChange: (enabled: boolean) => void;
};

/** The weekly cleanup of unused images, off by default. */
export function AutoCleanGroup({ auto, busy, onChange }: AutoCleanGroupProps) {
  const title = t("settings.docker.auto.title");
  const last = auto?.lastRunAt ? t("settings.docker.auto.last", { when: formatDateTime(auto.lastRunAt) }) : t("settings.docker.auto.never");
  return (
    <ListGroup anchor="settings.docker.auto" title={t("settings.docker.auto")} footer={t("settings.docker.auto.hint")}>
      <ListRow leading={<AppIcon icon={CalendarClock} tone="green" size={30} />} title={title} subtitle={auto ? last : undefined}
        trailing={<Toggle label={title} checked={auto?.enabled ?? false} disabled={!auto || busy} onChange={onChange} />} />
    </ListGroup>
  );
}
