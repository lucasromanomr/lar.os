import { type FormEvent, useState } from "react";
import type { DdnsDto } from "@/api/generated/DdnsDto";
import type { SaveDdnsDto } from "@/api/generated/SaveDdnsDto";
import { Button, Dialog, Segmented, TextField, Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "../Remote.module.css";
import { asProvider, FIELDS, type Provider } from "./ddnsView";

type Props = {
  current: DdnsDto | null;
  onCancel: () => void;
  /** Saves and answers `null`, or the key of the message to show. */
  onSave: (body: SaveDdnsDto) => Promise<MessageKey | null>;
};

/** Sets up dynamic DNS: the provider, the name and its token or update link. */
export function DdnsDialog({ current, onCancel, onSave }: Props) {
  const [provider, setProvider] = useState<Provider>(asProvider(current?.provider ?? "duckdns"));
  const [hostname, setHostname] = useState(current?.hostname ?? "");
  const [secret, setSecret] = useState("");
  const [enabled, setEnabled] = useState(current?.enabled ?? true);
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);
  const fields = FIELDS[provider];
  // The saved secret stays when the field is left empty, but only for the same provider.
  const keepsSecret = current?.provider === provider;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!secret.trim() && !keepsSecret) return setError("settings.remote.secret.empty");
    setSaving(true);
    setError(await onSave({ provider, hostname: hostname.trim(), secret: secret.trim(), enabled }));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.ddns.title")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-ddns-form" disabled={saving}>{t("common.save")}</Button>
        </>
      }>
      <form id="lar-ddns-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <Segmented label={t("settings.remote.ddns.provider")} value={provider} onChange={setProvider}
          options={[
            { value: "duckdns", label: "DuckDNS" },
            { value: "cloudflare", label: "Cloudflare" },
            { value: "custom", label: t("settings.remote.ddns.custom") },
          ]} />
        <TextField label={t(fields.name)} value={hostname} placeholder={fields.placeholder} autoComplete="off"
          autoCapitalize="none" spellCheck={false} onChange={(e) => setHostname(e.currentTarget.value)} />
        <TextField label={t(fields.secret)} value={secret} type="password" autoComplete="off" autoCapitalize="none"
          spellCheck={false} placeholder={keepsSecret ? t("settings.remote.ddns.keepSecret") : undefined}
          onChange={(e) => setSecret(e.currentTarget.value)} />
        <p className={styles.note}>{t(fields.hint)}</p>
        <label className={styles.switchRow}>
          {t("settings.remote.ddns.enabled")}
          <Toggle label={t("settings.remote.ddns.enabled")} checked={enabled} onChange={setEnabled} />
        </label>
        {error && <p className={styles.error} role="alert">{t(error)}</p>}
      </form>
    </Dialog>
  );
}
