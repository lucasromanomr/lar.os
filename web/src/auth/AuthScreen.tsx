import { ArrowRight } from "@/design/icons";
import { type FormEvent, useState } from "react";
import { api } from "@/api/client";
import type { AuthUser } from "@/api/contracts";
import { Button, TextField } from "@/design";
import { t } from "@/i18n";
import { Logo } from "@/shell/common/Logo";
import { Wallpaper } from "@/shell/common/Wallpaper";
import { authErrorKey } from "./authError";
import { CodeStep } from "./CodeStep";
import { PasskeyButton } from "./PasskeyButton";
import { type SetupProblem, setupProblem } from "./setupRules";
import styles from "./AuthScreen.module.css";

type Props = { mode: "setup" | "signin"; onDone: (user: AuthUser) => void };

/** First-access account creation, or sign-in, over the wallpaper. */
export function AuthScreen({ mode, onDone }: Props) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  // The message and the field it is shown under.
  const [error, setError] = useState<{ field: SetupProblem["field"]; text: string } | undefined>();
  const [busy, setBusy] = useState(false);
  // Set when the password was right and the account asks for a two-factor code.
  const [challenge, setChallenge] = useState<string | null>(null);
  const setup = mode === "setup";

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const problem = setup ? setupProblem(username, password, confirm) : null;
    if (problem) return setError({ field: problem.field, text: t(problem.key) });
    setBusy(true);
    setError(undefined);
    try {
      const credentials = { username: username.trim(), password };
      const reply = setup ? await api.setup(credentials) : await api.login(credentials);
      if ("challenge" in reply) {
        setChallenge(reply.challenge);
        setBusy(false);
        return;
      }
      onDone(reply);
    } catch (e) {
      setError({ field: setup ? "confirm" : "password", text: t(authErrorKey(e)) });
      setBusy(false);
    }
  };

  const restart = (message?: string) => {
    setChallenge(null);
    setPassword("");
    setError(message ? { field: "password", text: message } : undefined);
  };
  if (challenge) {
    return (
      <main className="centered-screen">
        <Wallpaper />
        <CodeStep challenge={challenge} onDone={onDone} onRestart={restart} />
      </main>
    );
  }
  return (
    <main className="centered-screen">
      <Wallpaper />
      <form className={`${styles.card} material-thick sq`} onSubmit={submit}>
        <Logo size={72} />
        <h1 className={styles.title}>{t(setup ? "auth.setup.title" : "auth.signin.title")}</h1>
        <p className={styles.subtitle}>{t(setup ? "auth.setup.subtitle" : "auth.signin.subtitle")}</p>
        <TextField label={t("auth.username")} name="username" autoComplete="username" autoCapitalize="none" required
          autoFocus value={username} onChange={(e) => setUsername(e.currentTarget.value)}
          error={error?.field === "username" ? error.text : undefined} />
        <TextField label={t("auth.password")} name="password" type="password" required
          autoComplete={setup ? "new-password" : "current-password"} value={password}
          onChange={(e) => setPassword(e.currentTarget.value)} error={error?.field === "password" ? error.text : undefined} />
        {setup && (
          <TextField label={t("auth.confirmPassword")} name="confirm" type="password" autoComplete="new-password" required
            value={confirm} onChange={(e) => setConfirm(e.currentTarget.value)}
            error={error?.field === "confirm" ? error.text : undefined} />
        )}
        <Button type="submit" variant="primary" size="lg" disabled={busy} icon={<ArrowRight aria-hidden="true" />} className={styles.submit}>
          {t(setup ? "auth.setup.submit" : "auth.signin.submit")}
        </Button>
        {!setup && <PasskeyButton onDone={onDone} onError={(text) => setError({ field: "password", text })} />}
      </form>
    </main>
  );
}
