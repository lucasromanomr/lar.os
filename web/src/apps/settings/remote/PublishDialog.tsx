import { type FormEvent, useState } from "react";
import type { PublishBody } from "@/api/generated/PublishBody";
import type { RouteDto } from "@/api/generated/RouteDto";
import { Button, Dialog, Select, TextField } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Remote.module.css";
import { normalizeHostname } from "./status";

type Props = {
  routes: readonly RouteDto[];
  onCancel: () => void;
  onSave: (body: PublishBody) => Promise<MessageKey | null>;
};

/** `"laros"` publishes LarOS itself; any other value is a route id. */
const SELF = "laros";

/** A public name on the internet for LarOS or one app, through the tunnel. */
export function PublishDialog({ routes, onCancel, onSave }: Props) {
  const [hostname, setHostname] = useState("");
  const [target, setTarget] = useState(SELF);
  const [nameError, setNameError] = useState<MessageKey | null>(null);
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const name = normalizeHostname(hostname);
    setNameError(name ? null : "settings.remote.domain.invalid");
    if (!name) return;
    setSaving(true);
    setError(await onSave({ hostname: name, routeId: target === SELF ? null : Number(target) }));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.publications.title")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-publish-form" disabled={saving}>{t("settings.remote.publish")}</Button>
        </>
      }>
      <form id="lar-publish-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <TextField label={t("settings.remote.publications.name")} value={hostname} placeholder="photos.example.com" autoFocus
          autoComplete="off" autoCapitalize="none" spellCheck={false} onChange={(e) => setHostname(e.currentTarget.value)}
          error={nameError ? t(nameError) : undefined} />
        <Select label={t("settings.remote.publications.opens")} value={target} onChange={setTarget}
          options={[
            { value: SELF, label: t("settings.remote.publications.self") },
            ...routes.map((r) => ({ value: String(r.id), label: r.appId ?? r.hostname })),
          ]} />
        <p className={styles.note}>{t(target === SELF ? "settings.remote.publications.selfHint" : "settings.remote.publications.appHint")}</p>
        {error && <p className={styles.error} role="alert">{t(error)}</p>}
      </form>
    </Dialog>
  );
}
