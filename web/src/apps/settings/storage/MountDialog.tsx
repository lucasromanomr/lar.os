import { useState } from "react";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import { remoteMountsApi } from "@/api/remoteMounts";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { errorMessageKey } from "../errorMessage";
import { EMPTY_FORM, type FormErrors, type MountForm, checkForm, formFromMount, toCreateRequest, toUpdateRequest } from "./mountForm";
import { MountFields } from "./MountFields";
import styles from "./Storage.module.css";

export type MountDialogProps = {
  /** `"new"` adds a location; a mount edits it. Render with a `key` per target to reset the form. */
  target: RemoteMountDto | "new";
  onClose: () => void;
  /** The saved entry, as the server answered. */
  onSaved: (mount: RemoteMountDto) => void;
};

/** Add or edit a network location. Saving a new one also mounts it. */
export function MountDialog({ target, onClose, onSaved }: MountDialogProps) {
  const editing = target === "new" ? null : target;
  const [form, setForm] = useState<MountForm>(() => (editing ? formFromMount(editing) : EMPTY_FORM));
  const [errors, setErrors] = useState<FormErrors>({});
  const [failure, setFailure] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const save = async () => {
    const found = checkForm(form, editing !== null);
    setErrors(found);
    if (Object.keys(found).length > 0) return;
    setSaving(true);
    setFailure(null);
    try {
      onSaved(editing ? await remoteMountsApi.update(editing.id, toUpdateRequest(form, editing)) : await remoteMountsApi.create(toCreateRequest(form)));
      onClose();
    } catch (cause) {
      setFailure(t(errorMessageKey(cause)));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t(editing ? "settings.storage.form.editTitle" : "settings.storage.form.addTitle")}
      description={t("settings.storage.form.description")}
      actions={
        <>
          <Button variant="plain" onClick={onClose}>{t("settings.cancel")}</Button>
          <Button variant="primary" disabled={saving} onClick={() => void save()}>{t(editing ? "settings.save" : "settings.storage.form.connect")}</Button>
        </>
      }
    >
      <MountFields form={form} errors={errors} editing={editing !== null} onChange={(change) => setForm((f) => ({ ...f, ...change }))} />
      {failure && <p className={styles.errorText} role="alert">{failure}</p>}
    </Dialog>
  );
}
