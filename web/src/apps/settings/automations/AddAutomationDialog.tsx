import { useState } from "react";
import { ApiError } from "@/api/client";
import { automationsApi } from "@/api/automations";
import type { AutomationDto } from "@/api/generated/AutomationDto";
import { Button, Dialog, Select, TextField } from "@/design";
import { t } from "@/i18n";
import { errorMessageKey } from "../errorMessage";
import { type AutomationForm, DAY_SETS, EMPTY_AUTOMATION, METRICS, THEN, WHEN, automationInput } from "./rules";
import { ArchiveFields } from "./ArchiveFields";
import { WhenFields } from "./WhenFields";
import styles from "./Automations.module.css";

type App = { id: string; name: string };
type Props = { apps: readonly App[]; onClose: () => void; onAdded: (a: AutomationDto) => void };

/** Name, "when" with its fields, "then" with the app it acts on. */
export function AddAutomationDialog({ apps, onClose, onAdded }: Props) {
  const first = apps[0]?.id ?? "";
  const [form, setForm] = useState<AutomationForm>({ ...EMPTY_AUTOMATION, watched: first, target: first });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const set = (change: Partial<AutomationForm>) => setForm((f) => ({ ...f, ...change }));
  const input = automationInput(form);

  const save = async () => {
    if (!input) return;
    setBusy(true);
    setError(null);
    try {
      onAdded(await automationsApi.add(input));
      onClose();
    } catch (cause) {
      setError(t(errorMessageKey(cause), cause instanceof ApiError ? cause.params : undefined));
    } finally {
      setBusy(false);
    }
  };

  const timed = form.when === "daily" || form.when === "every";
  const appAction = form.then !== "notify" && form.then !== "archive";
  const options = {
    when: WHEN.map((value) => ({ value, label: t(`settings.automations.kind.${value}`) })),
    then: THEN.filter((item) => timed || item !== "archive").map((value) => ({ value, label: t(`settings.automations.action.${value}`) })),
    days: (Object.keys(DAY_SETS) as (keyof typeof DAY_SETS)[]).map((value) => ({ value, label: t(`settings.automations.days.${value}`) })),
    metrics: METRICS.map((value) => ({ value, label: t(`settings.automations.metric.${value}`) })),
    apps: apps.map((a) => ({ value: a.id, label: a.name })),
  };
  const needsApp = (form.when === "appDown" || appAction) && apps.length === 0;
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.automations.add")}
      actions={<>
        <Button variant="plain" onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={!input || busy} onClick={() => void save()}>{t("settings.automations.save")}</Button>
      </>}>
      <div className={styles.form}>
        <TextField label={t("settings.automations.name")} placeholder={t("settings.automations.namePlaceholder")} maxLength={64}
          value={form.name} onChange={(e) => set({ name: e.target.value })} />
        <Select label={t("settings.automations.when")} options={options.when} value={form.when} onChange={(when) => {
          const reset = form.then === "archive" && when !== "daily" && when !== "every";
          set({ when, ...(reset ? { then: "notify", destination: null } : {}) });
        }} />
        <WhenFields form={form} set={set} options={options} />
        <Select label={t("settings.automations.then")} options={options.then} value={form.then} onChange={(then) => set({ then, destination: null })} />
        {form.then === "archive" && <ArchiveFields form={form} set={set} />}
        {appAction && apps.length > 0 && (
          <Select label={t("settings.automations.app")} options={options.apps} value={form.target} onChange={(target) => set({ target })} />
        )}
        {needsApp && <p className={styles.hint}>{t("settings.automations.noApps")}</p>}
        {error && <p className={styles.error} role="alert">{error}</p>}
      </div>
    </Dialog>
  );
}
