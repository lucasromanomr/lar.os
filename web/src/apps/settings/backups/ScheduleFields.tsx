import { Segmented, Select, TextField, Toggle } from "@/design";
import { type MessageKey, locale, t } from "@/i18n";
import { WEEKDAYS, weekdayName } from "../weekdays";
import type { PlanForm } from "./planForm";
import styles from "./Backups.module.css";

type Props = {
  form: PlanForm;
  error?: MessageKey;
  set: (patch: Partial<PlanForm>) => void;
};

/** When a plan runs by itself (off, every day or once a week, at a time) and its monthly restore test. */
export function ScheduleFields({ form, error, set }: Props) {
  const modes = (["off", "daily", "weekly"] as const).map((value) => ({ value, label: t(`settings.backups.form.repeat.${value}`) }));
  const days = WEEKDAYS.map((value) => ({ value, label: weekdayName(value, locale) }));
  return (
    <>
      <div className={styles.repeatRow}>
        {t("settings.backups.form.repeat")}
        <Segmented label={t("settings.backups.form.repeat")} options={modes} value={form.repeat} onChange={(repeat) => set({ repeat })} />
      </div>
      {form.repeat !== "off" && (
        <div className={styles.scheduleRow}>
          {form.repeat === "weekly" && (
            <Select label={t("settings.backups.form.weekday")} options={days} value={form.weekday} onChange={(weekday) => set({ weekday })} />
          )}
          <TextField label={t("settings.backups.form.time")} type="time" value={form.time}
            onChange={(e) => set({ time: e.currentTarget.value })} error={error ? t(error) : undefined} />
        </div>
      )}
      <p className={styles.note}>{t("settings.backups.form.repeatHint")}</p>
      <label className={styles.switchRow}>
        {t("settings.backups.form.restoreTest")}
        <Toggle label={t("settings.backups.form.restoreTest")} checked={form.restoreTest} onChange={(restoreTest) => set({ restoreTest })} />
      </label>
      <p className={styles.note}>{t("settings.backups.form.restoreTestHint")}</p>
    </>
  );
}
