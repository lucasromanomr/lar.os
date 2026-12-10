import { type FormEvent, useId, useState } from "react";
import { ApiError } from "@/api/client";
import type { SettingsDto as Settings } from "@/api/generated/SettingsDto";
import { settingsApi } from "@/api/settings";
import { TextField } from "@/design";
import { t } from "@/i18n";
import { deviceTimezone, timezoneLabel, timezoneList } from "./timezones";
import styles from "./Welcome.module.css";

type Props = { settings: Settings | null; formId: string; onSaved: (settings: Settings) => void; onBusy: (busy: boolean) => void };

/**
 * Second step: the server's display name and its time zone (used by schedules, backups
 * and the clock). The zone starts at this device's own.
 */
export function ServerStep({ settings, formId, onSaved, onBusy }: Props) {
  const [name, setName] = useState(settings?.name ?? "lar");
  const [zone, setZone] = useState(() => (settings && settings.timezone !== "UTC" ? settings.timezone : deviceTimezone()));
  const [error, setError] = useState<string>();
  const zoneId = useId();

  const save = async (event: FormEvent) => {
    event.preventDefault();
    onBusy(true);
    setError(undefined);
    try {
      onSaved(await settingsApi.patch({ name: name.trim(), timezone: zone }));
    } catch (caught) {
      setError(t(caught instanceof ApiError && caught.code === "invalid" ? "welcome.server.invalid" : "welcome.error"));
    } finally {
      onBusy(false);
    }
  };

  return (
    <form id={formId} className={styles.form} onSubmit={(event) => void save(event)}>
      <TextField
        label={t("welcome.server.name")}
        value={name}
        maxLength={63}
        required
        error={error}
        onChange={(e) => setName(e.currentTarget.value)}
      />
      <p className={styles.hint}>{t("welcome.server.nameHint")}</p>
      <label htmlFor={zoneId} className={styles.label}>
        {t("welcome.server.timezone")}
      </label>
      <select id={zoneId} className={`${styles.select} sq`} value={zone} onChange={(e) => setZone(e.currentTarget.value)}>
        {timezoneList(zone).map((z) => (
          <option key={z} value={z}>
            {timezoneLabel(z)}
          </option>
        ))}
      </select>
    </form>
  );
}
