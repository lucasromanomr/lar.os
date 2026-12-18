import { Moon } from "@/design/icons";
import { useState } from "react";
import type { QuietHoursDto } from "@/api/generated/QuietHoursDto";
import { notificationsApi } from "@/api/notifications";
import { AppIcon, ListGroup, ListRow, TextField, Toggle } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import type { Resource } from "../useResource";
import type { DeliveryDto } from "@/api/generated/DeliveryDto";
import { minutesToTime, timeToMinutes } from "./form";
import styles from "./Notifications.module.css";

const DEFAULT_QUIET: QuietHoursDto = { start: 22 * 60, end: 7 * 60 };

/** A nightly window when only critical notifications leave the server. */
export function QuietHoursGroup({ delivery }: { delivery: Resource<DeliveryDto> }) {
  const action = useAction();
  // Times being typed (an incomplete one is not sent); otherwise the saved window.
  const [pending, setPending] = useState<{ start: string; end: string } | null>(null);
  if (!delivery.data) return null;
  const quiet = delivery.data.quietHours;
  const shown = quiet ?? DEFAULT_QUIET;
  const times = pending ?? { start: minutesToTime(shown.start), end: minutesToTime(shown.end) };

  // The mail server goes back as saved: null password keeps it.
  const smtpBack = () => {
    const s = delivery.data?.smtp;
    return s ? { host: s.host, port: s.port, security: s.security, from: s.from, ...(s.username ? { username: s.username } : {}) } : null;
  };
  const save = (quietHours: QuietHoursDto | null) =>
    void action.run("quiet", async () => delivery.set(await notificationsApi.saveDelivery({ smtp: smtpBack(), quietHours })));
  const change = (which: "start" | "end", value: string) => {
    const next = { ...times, [which]: value };
    setPending(next);
    const start = timeToMinutes(next.start);
    const end = timeToMinutes(next.end);
    if (quiet && start !== null && end !== null && start !== end) save({ start, end });
  };

  return (
    <ListGroup anchor="settings.notifications.quiet" title={t("settings.notifications.quiet")} footer={<span className={action.error ? styles.error : undefined}>{action.error ?? t("settings.notifications.quietHint")}</span>}>
      <ListRow leading={<AppIcon icon={Moon} tone="purple" size={30} />} title={t("settings.notifications.quietOn")}
        trailing={<Toggle label={t("settings.notifications.quietOn")} checked={quiet !== null} disabled={action.busy !== null}
          onChange={(on) => save(on ? { start: timeToMinutes(times.start) ?? DEFAULT_QUIET.start, end: timeToMinutes(times.end) ?? DEFAULT_QUIET.end } : null)} />} />
      {quiet && <>
        <ListRow title={t("settings.notifications.quietFrom")}
          trailing={<TextField label={t("settings.notifications.quietFrom")} hideLabel type="time" className={styles.timeField} value={times.start}
            onChange={(e) => change("start", e.target.value)} />} />
        <ListRow title={t("settings.notifications.quietTo")}
          trailing={<TextField label={t("settings.notifications.quietTo")} hideLabel type="time" className={styles.timeField} value={times.end}
            onChange={(e) => change("end", e.target.value)} />} />
      </>}
    </ListGroup>
  );
}
