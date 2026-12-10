import type { ShareKindDto } from "@/api/generated/ShareKindDto";
import { Segmented, TextField, Toggle } from "@/design";
import { t } from "@/i18n";
import { type FormErrors, type MountForm, suggestName } from "./mountForm";
import { ShareBrowser } from "./ShareBrowser";
import styles from "./Storage.module.css";

export type MountFieldsProps = {
  form: MountForm;
  errors: FormErrors;
  /** Editing: the protocol is fixed and an empty password keeps the stored one. */
  editing: boolean;
  onChange: (change: Partial<MountForm>) => void;
};

const KINDS: ReadonlyArray<{ value: ShareKindDto; label: string }> = [
  { value: "smb", label: "SMB" },
  { value: "nfs", label: "NFS" },
];

/** Fields of the network location form. */
export function MountFields({ form, errors, editing, onChange }: MountFieldsProps) {
  const err = (field: keyof MountForm) => (errors[field] ? t(errors[field]) : undefined);
  return (
    <>
      {!editing && <Segmented label={t("settings.storage.form.kind")} options={KINDS} value={form.kind} onChange={(kind) => onChange({ kind })} />}
      <TextField label={t("settings.storage.form.host")} placeholder="nas.local" value={form.host} error={err("host")}
        autoCapitalize="off" autoCorrect="off" spellCheck={false} onChange={(e) => onChange({ host: e.target.value })} />
      {/* A new host or protocol starts a new browser: another server's shares must never be offered. */}
      <ShareBrowser key={`${form.kind}:${form.host.trim()}`} host={form.host} kind={form.kind} onPick={(share) => onChange({ share })} />
      <TextField label={t(form.kind === "smb" ? "settings.storage.form.share" : "settings.storage.form.export")}
        placeholder={form.kind === "smb" ? "Photos" : "/srv/photos"} value={form.share} error={err("share")}
        autoCapitalize="off" spellCheck={false} onChange={(e) => onChange({ share: e.target.value })} />
      <TextField label={t("settings.storage.form.name")} placeholder={suggestName(form)} value={form.name} error={err("name")}
        onChange={(e) => onChange({ name: e.target.value })} />
      {form.kind === "smb" && (
        <div className={styles.pair}>
          <TextField label={t("settings.storage.form.username")} placeholder={t("settings.storage.form.guest")} value={form.username}
            error={err("username")} autoCapitalize="off" autoComplete="off" onChange={(e) => onChange({ username: e.target.value })} />
          <TextField label={t("settings.storage.form.password")} type="password" autoComplete="new-password" value={form.password}
            placeholder={editing ? t("settings.storage.form.keepPassword") : ""} onChange={(e) => onChange({ password: e.target.value })} />
        </div>
      )}
      <label className={styles.toggleLine}>
        <span>{t("settings.storage.form.readOnly")}</span>
        <Toggle label={t("settings.storage.form.readOnly")} checked={form.readOnly} onChange={(readOnly) => onChange({ readOnly })} />
      </label>
      <label className={styles.toggleLine}>
        <span>{t("settings.storage.form.autoMount")}</span>
        <Toggle label={t("settings.storage.form.autoMount")} checked={form.autoMount} onChange={(autoMount) => onChange({ autoMount })} />
      </label>
    </>
  );
}
