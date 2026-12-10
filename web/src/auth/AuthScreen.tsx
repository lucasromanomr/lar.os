import { type FormEvent, useId, useState } from "react";
import { ApiError, api } from "../api/client";
import type { AuthUser } from "../api/contracts";
import { t } from "../i18n";
import { Logo } from "../shell/Logo";

type Props = { mode: "setup" | "signin"; onDone: (user: AuthUser) => void };

function errorText(error: unknown): string {
  if (!(error instanceof ApiError)) return t("auth.error.generic");
  switch (error.code) {
    case "unauthorized":
      return t("auth.error.invalidCredentials");
    case "rate_limited":
      return t("auth.error.rateLimited");
    case "network":
      return t("auth.error.network");
    default:
      return t("auth.error.generic");
  }
}

export function AuthScreen({ mode, onDone }: Props) {
  const id = useId();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const setup = mode === "setup";

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (setup && password !== confirm) {
      setError(t("auth.error.mismatch"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const credentials = { username: username.trim(), password };
      onDone(setup ? await api.setup(credentials) : await api.login(credentials));
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  };

  return (
    <main className="wallpaper center-screen">
      <form className="auth-card sq" onSubmit={submit} aria-describedby={error ? `${id}-error` : undefined}>
        <Logo className="auth-logo" />
        <h1>{t(setup ? "auth.setup.title" : "auth.signin.title")}</h1>
        <p className="muted">{t(setup ? "auth.setup.subtitle" : "auth.signin.subtitle")}</p>

        <label className="field">
          <span>{t("auth.username")}</span>
          <input
            className="input sq"
            name="username"
            autoComplete="username"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            required
            value={username}
            onChange={(e) => setUsername(e.target.value)}
          />
        </label>
        <label className="field">
          <span>{t("auth.password")}</span>
          <input
            className="input sq"
            type="password"
            name="password"
            autoComplete={setup ? "new-password" : "current-password"}
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        {setup && (
          <label className="field">
            <span>{t("auth.confirmPassword")}</span>
            <input
              className="input sq"
              type="password"
              name="confirm-password"
              autoComplete="new-password"
              required
              value={confirm}
              onChange={(e) => setConfirm(e.target.value)}
            />
          </label>
        )}

        {error && (
          <p className="form-error" id={`${id}-error`} role="alert">
            {error}
          </p>
        )}

        <button className="btn btn-primary btn-lg btn-block sq" type="submit" disabled={busy}>
          {t(setup ? "auth.setup.submit" : "auth.signin.submit")}
        </button>
      </form>
    </main>
  );
}
