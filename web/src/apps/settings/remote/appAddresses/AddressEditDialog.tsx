import { useEffect, useId, useRef, useState, type RefObject } from "react";
import { apiErrorKey } from "@/api/errorKey";
import { appAddressesApi } from "@/api/remoteAccess";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../../useAction";
import formStyles from "../Remote.module.css";
import { AddressHostname } from "./AddressHostname";
import { typedName, type AddressRow } from "./addressPresentation";
import styles from "./AppAddressRow.module.css";

type Props = {
  row: AddressRow;
  suffix: string;
  returnFocus: RefObject<HTMLButtonElement | null>;
  onClose: () => void;
  onSaved: () => void;
};

/** Edits just the name and lets the server check it once on save. */
export function AddressEditDialog({ row, suffix, returnFocus, onClose, onSaved }: Props) {
  const form = useId();
  const input = useRef<HTMLInputElement>(null);
  const initial = row.label ?? row.automaticHostname?.split(".")[0] ?? "";
  const [value, setValue] = useState(initial);
  const action = useAction((error) => apiErrorKey(error, {}, "appAddresses.rows.saveFailed"));
  const name = typedName(value);
  const busy = action.busy !== null;
  const canSave = !busy && Boolean(name) && name !== typedName(initial);

  useEffect(() => {
    if (action.error) input.current?.focus();
  }, [action.error]);

  async function save(restore: boolean) {
    if (busy || (!restore && !canSave)) return;
    const saved = await action.run(restore ? "reset" : "save", () => restore
      ? appAddressesApi.resetName(row.appId)
      : appAddressesApi.setName(row.appId, { label: name }));
    if (saved) onSaved();
  }

  return <Dialog open title={t("appAddresses.rows.editTitle", { app: row.name })}
    description={t("appAddresses.rows.changeWarning")} returnFocus={returnFocus}
    onOpenChange={(open) => { if (!open && !busy) onClose(); }}
    actions={<>
      <Button disabled={busy} onClick={onClose}>{t("common.cancel")}</Button>
      <Button variant="primary" type="submit" form={form} disabled={!canSave}>
        {t(busy ? "appAddresses.saving" : "common.save")}
      </Button>
    </>}>
    <form id={form} className={formStyles.form} onSubmit={(event) => { event.preventDefault(); void save(false); }}>
      <TextField label={t("appAddresses.rows.name")} name="app-address-name" ref={input}
        suffix={<AddressHostname hostname={suffix} />} autoComplete="off" autoCapitalize="none" spellCheck={false}
        value={value} disabled={busy} error={action.error ?? undefined}
        onChange={(event) => { setValue(event.currentTarget.value); action.clearError(); }} />
      {row.label && <Button className={styles.automatic} variant="plain" disabled={busy} onClick={() => void save(true)}>
        {t("appAddresses.rows.automatic")}
      </Button>}
      <p className={styles.preview} aria-live="polite">
        {name && <>{t("appAddresses.rows.preview")} <AddressHostname hostname={`${name}${suffix}`} prefix="https://" /></>}
      </p>
    </form>
  </Dialog>;
}
