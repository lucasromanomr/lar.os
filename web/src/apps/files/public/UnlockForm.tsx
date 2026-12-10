import { ArrowRight } from "@/design/icons";
import { type FormEvent, useState } from "react";
import { publicShareApi } from "@/api/shareLinks";
import { Button, TextField } from "@/design";
import { t } from "@/i18n";
import { publicErrorKey } from "./publicError";
import styles from "./SharePage.module.css";

export type UnlockFormProps = { token: string; onUnlocked: () => void };

/** Password prompt for a protected link; the server answers with a short-lived cookie. */
export function UnlockForm({ token, onUnlocked }: UnlockFormProps) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | undefined>();
  const [busy, setBusy] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(undefined);
    try {
      await publicShareApi.unlock(token, password);
      onUnlocked();
    } catch (e) {
      setError(t(publicErrorKey(e)));
      setBusy(false);
    }
  };

  return (
    <form className={styles.unlock} onSubmit={submit}>
      <p className={styles.meta}>{t("share.public.lockedHint")}</p>
      <TextField label={t("share.public.password")} name="password" type="password" autoComplete="off" required autoFocus
        value={password} onChange={(e) => setPassword(e.currentTarget.value)} error={error} />
      <Button type="submit" variant="primary" size="lg" disabled={busy || !password} icon={<ArrowRight aria-hidden="true" />} className={styles.submit}>
        {t("share.public.open")}
      </Button>
    </form>
  );
}
