import { type FormEvent, useState } from "react";
import { Button, Dialog, TextField } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Remote.module.css";

type Props = {
  title: string;
  label: string;
  hint: string;
  onCancel: () => void;
  /** Saves and answers `null`, or the key of the message to show. */
  onSave: (value: string) => Promise<MessageKey | null>;
};

/** Asks for one secret (a token or a key). The value is never shown again after saving. */
export function SecretDialog({ title, label, hint, onCancel, onSave }: Props) {
  const [value, setValue] = useState("");
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!value.trim()) return setError("settings.remote.secret.empty");
    setSaving(true);
    setError(await onSave(value.trim()));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={title}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-secret-form" disabled={saving}>{t("common.save")}</Button>
        </>
      }>
      <form id="lar-secret-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <TextField label={label} value={value} autoFocus autoComplete="off" autoCapitalize="none" spellCheck={false}
          type="password" onChange={(e) => setValue(e.currentTarget.value)} />
        <p className={styles.note}>{hint}</p>
        {error && <p className={styles.error} role="alert">{t(error)}</p>}
      </form>
    </Dialog>
  );
}
