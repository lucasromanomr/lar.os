import { TextField } from "@/design";
import { type MessageKey, t } from "@/i18n";
import type { PlanForm } from "./planForm";
import styles from "./Backups.module.css";

type Field = "last" | "daily" | "weekly" | "monthly";

const FIELDS: ReadonlyArray<[Field, MessageKey]> = [
  ["last", "settings.backups.form.keepLast"],
  ["daily", "settings.backups.form.keepDaily"],
  ["weekly", "settings.backups.form.keepWeekly"],
  ["monthly", "settings.backups.form.keepMonthly"],
];

type Props = {
  form: PlanForm;
  error?: MessageKey;
  set: (patch: Partial<PlanForm>) => void;
};

/** How many copies are kept: the last few, then one per day, week and month. */
export function RetentionFields({ form, error, set }: Props) {
  return (
    <>
      <div className={styles.retention}>
        {FIELDS.map(([field, label]) => (
          <TextField key={field} label={t(label)} value={form[field]} inputMode="numeric"
            onChange={(e) => set({ [field]: e.currentTarget.value })} />
        ))}
      </div>
      {error ? <p className={styles.error} role="alert">{t(error)}</p>
        : <p className={styles.note}>{t("settings.backups.form.retentionHint")}</p>}
    </>
  );
}
