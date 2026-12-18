import { type FormEvent, useId, useState } from "react";
import { apiErrorKey } from "@/api/errorKey";
import type { SettingsDto as Settings } from "@/api/generated/SettingsDto";
import { TextField } from "@/design";
import { t } from "@/i18n";
import { getServerSettings, patchServerSettings } from "@/shell/common/serverSettings";
import { deviceTimezone, timezoneLabel, timezoneList } from "./timezones";
import styles from "./Welcome.module.css";

type Props = {
  settings: Settings | null;
  /** Trial mode (`LAR_TRIAL`): the machine's time zone belongs to the existing installation, so it is only shown. */
  trialMode: boolean;
  /** The step was saved before: the stored zone is the user's choice, even UTC. */
  saved: boolean;
  formId: string;
  onSaved: (settings: Settings) => void;
  onBusy: (busy: boolean) => void;
};

/**
 * Second step: the server's display name and its time zone (used by schedules, backups
 * and the clock). The zone starts at this device's own, except in trial mode, where the
 * server's zone is shown read-only and never sent.
 */
export function ServerStep({ settings, trialMode, saved, formId, onSaved, onBusy }: Props) {
  const [name, setName] = useState(settings?.name ?? "lar");
  // UTC is the server's untouched default, so this device's zone is offered instead, but only
  // until the user has saved a zone here.
  const [zone, setZone] = useState(() => (settings && (saved || settings.timezone !== "UTC") ? settings.timezone : deviceTimezone()));
  const [error, setError] = useState<string>();
  const zoneId = useId();

  const save = async (event: FormEvent) => {
    event.preventDefault();
    onBusy(true);
    setError(undefined);
    try {
      const patch = trialMode ? { name: name.trim() } : { name: name.trim(), timezone: zone };
      // Through the shared store, so the desktop, the page title and Settings get the new values.
      await patchServerSettings(patch);
      const next = getServerSettings();
      if (next) onSaved(next);
    } catch (caught) {
      setError(t(apiErrorKey(caught, { invalid: "welcome.server.invalid" }, "welcome.error")));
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
      {trialMode ? (
        <>
          <output id={zoneId} className={`${styles.select} ${styles.readOnly} sq`}>{timezoneLabel(settings?.timezone ?? "UTC")}</output>
          <p className={styles.hint}>{t("welcome.server.timezoneTrial")}</p>
        </>
      ) : (
        <select id={zoneId} className={`${styles.select} sq`} value={zone} onChange={(e) => setZone(e.currentTarget.value)}>
          {timezoneList(zone).map((z) => (
            <option key={z} value={z}>
              {timezoneLabel(z)}
            </option>
          ))}
        </select>
      )}
    </form>
  );
}
