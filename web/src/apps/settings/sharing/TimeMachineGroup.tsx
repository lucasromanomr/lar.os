import { History } from "@/design/icons";
import { type FormEvent, useState } from "react";
import type { SetTimeMachineRequest } from "@/api/generated/SetTimeMachineRequest";
import type { TimeMachineDto } from "@/api/generated/TimeMachineDto";
import { AppIcon, Button, ListGroup, ListRow, TextField, Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import { timeMachineErrors, timeMachineRequest, type TimeMachineForm, timeMachineForm } from "./timeMachine";
import styles from "./Sharing.module.css";

type Props = {
  value: TimeMachineDto;
  /** Share names already taken; the destination's name must differ from all of them. */
  taken: readonly string[];
  onSave: (body: SetTimeMachineRequest) => Promise<MessageKey | null>;
};

/** Time Machine destination for Macs: switch, name, folder, size limit and allowed users. */
export function TimeMachineGroup({ value, taken, onSave }: Props) {
  const [form, setForm] = useState<TimeMachineForm>(() => timeMachineForm(value));
  const [submitted, setSubmitted] = useState(false);
  const [status, setStatus] = useState<{ error: MessageKey | null; saved: boolean }>({ error: null, saved: false });
  const [saving, setSaving] = useState(false);
  const errors = timeMachineErrors(form, taken);
  const set = (patch: Partial<TimeMachineForm>) => {
    setForm((prev) => ({ ...prev, ...patch }));
    setStatus({ error: null, saved: false });
  };
  const err = (key: MessageKey | undefined) => (submitted && key ? t(key) : undefined);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setSubmitted(true);
    if (Object.keys(errors).length > 0) return;
    setSaving(true);
    const error = await onSave(timeMachineRequest(form));
    setSaving(false);
    setStatus({ error, saved: error === null });
  };

  return (
    <ListGroup anchor="settings.sharing.tm" title={t("settings.sharing.tm")} footer={t("settings.sharing.tm.hint")}>
      <ListRow
        leading={<AppIcon icon={History} tone="green" size={30} />}
        title={t("settings.sharing.tm.enabled")}
        trailing={<Toggle label={t("settings.sharing.tm.enabled")} checked={form.enabled} disabled={saving} onChange={(enabled) => set({ enabled })} />}
      />
      <li>
        <form className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
          {/* Frozen while saving, so the answer is never shown as "Saved" for edits made after it was sent. */}
          <div className={styles.tmFields}>
            <TextField label={t("settings.sharing.name")} value={form.name} disabled={saving} autoComplete="off"
              onChange={(e) => set({ name: e.currentTarget.value })} error={err(errors.name)} />
            <TextField label={t("settings.sharing.folder")} value={form.path} disabled={saving} autoComplete="off"
              onChange={(e) => set({ path: e.currentTarget.value })} error={err(errors.path)} />
            <TextField label={t("settings.sharing.tm.quota")} value={form.quota} disabled={saving} inputMode="numeric" placeholder={t("settings.sharing.tm.noLimit")}
              onChange={(e) => set({ quota: e.currentTarget.value })} error={err(errors.quota)} />
            <TextField label={t("settings.sharing.users")} value={form.users} disabled={saving} autoComplete="off" autoCapitalize="none"
              onChange={(e) => set({ users: e.currentTarget.value })} error={err(errors.users)} />
          </div>
          <div className={styles.tmActions}>
            {status.error && <p className={styles.error} role="alert">{t(status.error)}</p>}
            {status.saved && <p className={styles.note} role="status">{t("settings.sharing.tm.saved")}</p>}
            <Button variant="primary" size="sm" type="submit" disabled={saving}>{t("settings.sharing.save")}</Button>
          </div>
        </form>
      </li>
    </ListGroup>
  );
}
