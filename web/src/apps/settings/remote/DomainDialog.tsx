import { type FormEvent, useState } from "react";
import type { AcmeOverviewDto } from "@/api/generated/AcmeOverviewDto";
import type { AcmeSettingsRequest } from "@/api/generated/AcmeSettingsRequest";
import type { ChallengeMethodDto } from "@/api/generated/ChallengeMethodDto";
import { Button, Dialog, Segmented, TextField, Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Remote.module.css";
import { normalizeHostname } from "./status";

type Props = {
  current: AcmeOverviewDto;
  onCancel: () => void;
  onSave: (body: AcmeSettingsRequest) => Promise<MessageKey | null>;
};

/** The own domain for Let's Encrypt: name, contact e-mail, how to prove ownership, test mode. */
export function DomainDialog({ current, onCancel, onSave }: Props) {
  const [domain, setDomain] = useState(current.domain ?? "");
  const [email, setEmail] = useState(current.email ?? "");
  const [method, setMethod] = useState<ChallengeMethodDto>(current.method);
  const [staging, setStaging] = useState(current.staging);
  const [domainError, setDomainError] = useState<MessageKey | null>(null);
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const name = normalizeHostname(domain);
    setDomainError(name ? null : "settings.remote.domain.invalid");
    if (!name) return;
    setSaving(true);
    setError(await onSave({ domain: name, email: email.trim(), method, staging }));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.domain.edit")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-domain-form" disabled={saving}>{t("common.save")}</Button>
        </>
      }>
      <form id="lar-domain-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <TextField label={t("settings.remote.domain.name")} value={domain} placeholder="home.example.com" autoFocus
          autoComplete="off" autoCapitalize="none" spellCheck={false} onChange={(e) => setDomain(e.currentTarget.value)}
          error={domainError ? t(domainError) : undefined} />
        <TextField label={t("settings.remote.domain.email")} value={email} type="email" autoComplete="email"
          onChange={(e) => setEmail(e.currentTarget.value)} />
        <p className={styles.note}>{t("settings.remote.domain.emailHint")}</p>
        <Segmented label={t("settings.remote.domain.method")} value={method} onChange={setMethod}
          options={[
            { value: "dns01", label: t("settings.remote.domain.dns01") },
            { value: "http01", label: t("settings.remote.domain.http01") },
          ]} />
        <p className={styles.note}>{t(method === "dns01" ? "settings.remote.domain.dns01Hint" : "settings.remote.domain.http01Hint")}</p>
        <label className={styles.switchRow}>
          {t("settings.remote.domain.staging")}
          <Toggle label={t("settings.remote.domain.staging")} checked={staging} onChange={setStaging} />
        </label>
        <p className={styles.note}>{t("settings.remote.domain.stagingHint")}</p>
        {error && <p className={styles.error} role="alert">{t(error)}</p>}
      </form>
    </Dialog>
  );
}
