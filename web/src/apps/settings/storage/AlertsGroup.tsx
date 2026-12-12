import { BellRing } from "@/design/icons";
import type { DiskAlertDto } from "@/api/generated/DiskAlertDto";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { issueKey } from "./diskLogic";
import { formatDateTime } from "./format";

export type AlertsGroupProps = {
  alerts: readonly DiskAlertDto[];
  busy: string | null;
  onDismiss: (id: number) => void;
};

/** Health alerts not yet seen: which disk got worse, when and why. Hidden when there are none. */
export function AlertsGroup({ alerts, busy, onDismiss }: AlertsGroupProps) {
  const open = alerts.filter((a) => !a.dismissed);
  if (open.length === 0) return null;
  return (
    <ListGroup anchor="settings.storage.alerts" title={t("settings.storage.alerts")}>
      {open.map((alert) => (
        <ListRow
          key={alert.id}
          leading={<AppIcon icon={BellRing} tone={alert.current === "failing" ? "red" : "orange"} size={30} />}
          title={t("settings.storage.alert.title", {
            disk: alert.model ?? alert.disk,
            from: t(`settings.storage.status.${alert.previous}`),
            to: t(`settings.storage.status.${alert.current}`),
          })}
          subtitle={[formatDateTime(alert.createdAt), ...alert.issues.map((code) => t(issueKey(code)))].join(" · ")}
          trailing={<Button size="sm" variant="plain" disabled={busy === `alert:${alert.id}`} onClick={() => onDismiss(alert.id)}>{t("settings.storage.dismiss")}</Button>}
        />
      ))}
    </ListGroup>
  );
}
