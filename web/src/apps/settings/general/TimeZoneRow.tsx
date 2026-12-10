import { Clock4 } from "@/design/icons";
import { useMemo, useState } from "react";
import { AppIcon, ListRow, Select } from "@/design";
import { t } from "@/i18n";
import { patchServerSettings } from "@/shell/common/serverSettings";
import { errorMessageKey } from "../errorMessage";
import { browserTimeZones, timeZoneOptions } from "./timeZones";
import styles from "./General.module.css";

/** Server time zone (applied to the machine by the server, used by schedules). */
export function TimeZoneRow({ timezone }: { timezone: string | undefined }) {
  const [error, setError] = useState<string | null>(null);
  const options = useMemo(() => timeZoneOptions(timezone ?? "UTC", browserTimeZones()), [timezone]);
  const change = (next: string) => {
    setError(null);
    patchServerSettings({ timezone: next }).catch((cause: unknown) => setError(t(errorMessageKey(cause))));
  };
  return (
    <ListRow
      leading={<AppIcon icon={Clock4} tone="indigo" size={30} />}
      title={t("settings.general.timezone")}
      subtitle={error ? <span className={styles.error}>{error}</span> : undefined}
      trailing={<Select label={t("settings.general.timezone")} hideLabel className={styles.zoneField} options={options}
        value={timezone ?? "UTC"} onChange={change} disabled={timezone === undefined} />}
    />
  );
}
