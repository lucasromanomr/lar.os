import { Segmented, Select, TextField, Toggle } from "@/design";
import { type MessageKey, locale, t } from "@/i18n";
import { WEEKDAYS, weekdayName } from "../weekdays";
import type { PlanForm } from "./planForm";
import styles from "./Backups.module.css";

type Props = {
  form: PlanForm;
  error?: MessageKey;
  dayError?: MessageKey;
  set: (patch: Partial<PlanForm>) => void;
};

/** Manual, daily, weekly or monthly schedules and the independent monthly restore test. */
export function ScheduleFields({ form, error, dayError, set }: Props) {
  const modes = (["off", "daily", "weekly", "monthly"] as const).map((value) => ({ value, label: t(`settings.backups.form.repeat.${value}`) }));
  const days = WEEKDAYS.map((value) => ({ value, label: weekdayName(value, locale) }));
  return (
    <>
      <div className={styles.repeatRow}>
        {t("settings.backups.form.repeat")}
        <Segmented className={styles.scheduleModes} label={t("settings.backups.form.repeat")} options={modes} value={form.repeat} onChange={(repeat) => set({ repeat })} />
      </div>
      {form.repeat !== "off" && (
        <div className={styles.scheduleRow}>
          {form.repeat === "weekly" && (
            <Select label={t("settings.backups.form.weekday")} options={days} value={form.weekday} onChange={(weekday) => set({ weekday })} />
          )}
          {form.repeat === "monthly" && <TextField label={t("settings.backups.form.dayOfMonth")} type="number" min="1" max="31" value={form.dayOfMonth}
            onChange={(e) => set({ dayOfMonth: e.currentTarget.value })} error={dayError ? t(dayError) : undefined} />}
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
