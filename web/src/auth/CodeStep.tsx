import { ArrowRight, ChevronLeft } from "@/design/icons";
import { type FormEvent, useState } from "react";
import type { AuthUser } from "@/api/contracts";
import { twoFactorApi } from "@/api/twoFactor";
import { Button, TextField } from "@/design";
import { t } from "@/i18n";
import { authErrorKey } from "./authError";
import styles from "./AuthScreen.module.css";

type Props = {
  /** Handed out by the password step; lasts five minutes and five tries. */
  challenge: string;
  onDone: (user: AuthUser) => void;
  /** Back to the password, also where an expired challenge sends the user. */
  onRestart: (message?: string) => void;
};

/** Second sign-in step for accounts with two-factor on: a code from the app or a recovery code. */
export function CodeStep({ challenge, onDone, onRestart }: Props) {
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | undefined>();
  const [busy, setBusy] = useState(false);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(undefined);
    try {
      onDone(await twoFactorApi.signIn({ challenge, code: code.trim() }));
    } catch (e) {
      const key = authErrorKey(e);
      if (key === "auth.error.challengeExpired") return onRestart(t(key));
      setError(t(key));
      setBusy(false);
    }
  };
  return (
    <form className={`${styles.card} material-thick sq`} onSubmit={submit}>
      <h1 className={styles.title}>{t("auth.code.title")}</h1>
      <p className={styles.subtitle}>{t("auth.code.subtitle")}</p>
      <TextField label={t("auth.code.label")} name="code" autoComplete="one-time-code" inputMode="text" autoCapitalize="none"
        required autoFocus value={code} onChange={(e) => setCode(e.currentTarget.value)} error={error} />
      <Button type="submit" variant="primary" size="lg" disabled={busy} icon={<ArrowRight aria-hidden="true" />} className={styles.submit}>
        {t("auth.code.submit")}
      </Button>
      <Button variant="plain" icon={<ChevronLeft aria-hidden="true" />} onClick={() => onRestart()}>{t("auth.code.back")}</Button>
    </form>
  );
}
