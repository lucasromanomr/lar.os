import { type FormEvent, useState } from "react";
import type { AppDto } from "@/api/generated/AppDto";
import type { PlanDto } from "@/api/generated/PlanDto";
import { Button, Sheet, SheetFooter, TextField } from "@/design";
import { type MessageKey, t } from "@/i18n";
import { PlanContentFields } from "./PlanContentFields";
import { type PlanErrors, type PlanForm, emptyPlanForm, formFromPlan, validatePlan } from "./planForm";
import { RetentionFields } from "./RetentionFields";
import { ScheduleFields } from "./ScheduleFields";
import styles from "./Backups.module.css";

type Props = {
  /** The plan to edit, or `null` for a new one. */
  plan: PlanDto | null;
  apps: readonly AppDto[];
  onCancel: () => void;
  /** Saves; answers `null`, or the server's refusal as text. */
  onSave: (form: PlanForm) => Promise<string | null>;
};

/** Create or edit a backup: name, where the copies go and their password, what is copied, how many are kept. */
export function PlanDialog({ plan, apps, onCancel, onSave }: Props) {
  const creating = plan === null;
  const [form, setForm] = useState<PlanForm>(plan ? formFromPlan(plan) : emptyPlanForm());
  const [errors, setErrors] = useState<PlanErrors>({});
  const [serverError, setServerError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const set = (patch: Partial<PlanForm>) => setForm((prev) => ({ ...prev, ...patch }));
  const err = (key: MessageKey | undefined) => (key ? t(key) : undefined);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (saving) return;
    const found = validatePlan(form, creating);
    setErrors(found);
    if (Object.keys(found).length > 0) return;
    setSaving(true);
    setServerError(await onSave(form));
    setSaving(false);
  };

  return (
    <Sheet open closeLabel={t("common.close")} onOpenChange={(open) => !open && !saving && onCancel()}
      title={creating ? t("settings.backups.form.addTitle") : t("settings.backups.form.editTitle", { name: plan.settings.name })}>
      <form id="lar-backup-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <TextField label={t("settings.backups.form.name")} value={form.name} autoComplete="off" autoFocus
          placeholder={t("settings.backups.form.namePlaceholder")}
          onChange={(e) => set({ name: e.currentTarget.value })} error={err(errors.name)} />
        {creating && <>
          <TextField label={t("settings.backups.form.folder")} value={form.folder} autoComplete="off"
            placeholder="Volumes/Disk/Backups" onChange={(e) => set({ folder: e.currentTarget.value })} error={err(errors.folder)} />
          <p className={styles.note}>{t("settings.backups.form.folderHint")}</p>
          <TextField label={t("settings.backups.form.password")} type="password" value={form.password} autoComplete="new-password"
            onChange={(e) => set({ password: e.currentTarget.value })} error={err(errors.password)} />
          <TextField label={t("settings.backups.form.confirm")} type="password" value={form.confirm} autoComplete="new-password"
            onChange={(e) => set({ confirm: e.currentTarget.value })} error={err(errors.confirm)} />
          <p className={styles.warning}>{t("settings.backups.form.passwordWarning")}</p>
        </>}
        <PlanContentFields form={form} apps={apps} set={set} />
        <ScheduleFields form={form} error={errors.time} dayError={errors.dayOfMonth} set={set} />
        <RetentionFields form={form} error={errors.retention} set={set} />
      </form>
      <SheetFooter start={serverError && <p className={styles.error} role="alert">{serverError}</p>}>
        <Button variant="plain" onClick={onCancel} disabled={saving}>{t("common.cancel")}</Button>
        <Button variant="primary" type="submit" form="lar-backup-form" disabled={saving}>{t("settings.backups.form.save")}</Button>
      </SheetFooter>
    </Sheet>
  );
}
