import { Select, TextField } from "@/design";
import { t } from "@/i18n";
import type { AutomationForm, DaySet } from "./rules";
import styles from "./Automations.module.css";

type Option<T extends string> = { value: T; label: string };
type Props = {
  form: AutomationForm;
  set: (change: Partial<AutomationForm>) => void;
  options: { days: Option<DaySet>[]; metrics: Option<AutomationForm["metric"]>[]; apps: Option<string>[] };
};

/** The fields the chosen "when" needs. */
export function WhenFields({ form, set, options }: Props) {
  switch (form.when) {
    case "daily":
      return (
        <div className={styles.grid}>
          <TextField label={t("settings.automations.time")} type="time" value={form.time} onChange={(e) => set({ time: e.target.value })} />
          <Select label={t("settings.automations.days")} options={options.days} value={form.days} onChange={(days) => set({ days })} />
        </div>
      );
    case "every":
      return <TextField label={t("settings.automations.hours")} inputMode="numeric" value={form.hours} onChange={(e) => set({ hours: e.target.value })} />;
    case "above":
      return (
        <>
          <Select label={t("settings.automations.metric")} options={options.metrics} value={form.metric} onChange={(metric) => set({ metric })} />
          <div className={styles.grid}>
            <TextField label={t("settings.automations.limit")} inputMode="decimal" value={form.limit} onChange={(e) => set({ limit: e.target.value })} />
            <TextField label={t("settings.automations.minutes")} inputMode="numeric" value={form.minutes} onChange={(e) => set({ minutes: e.target.value })} />
          </div>
        </>
      );
    case "appDown":
      return options.apps.length > 0
        ? <Select label={t("settings.automations.app")} options={options.apps} value={form.watched} onChange={(watched) => set({ watched })} />
        : null;
  }
}
