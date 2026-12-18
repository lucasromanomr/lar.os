import { useEffect, useId, useState } from "react";
import { api } from "@/api/client";
import type { SettingsDto as Settings } from "@/api/generated/SettingsDto";
import { settingsApi } from "@/api/settings";
import { openSettingsPage } from "@/apps/settings/navigation";
import { Button, Spinner, cx, getAppearance } from "@/design";
import { t } from "@/i18n";
import { Logo } from "@/shell/common/Logo";
import { Wallpaper } from "@/shell/common/Wallpaper";
import { AppearanceStep } from "./AppearanceStep";
import { DoneStep, type WelcomeDestination } from "./DoneStep";
import { LanguageStep } from "./LanguageStep";
import { ServerStep } from "./ServerStep";
import { STEPS, type Step, nextStep, previousStep, storeStep, storedStep } from "./steps";
import styles from "./Welcome.module.css";

type Props = { onDone: () => void };

/**
 * First-run wizard, right after the account is created: language, server name and time zone,
 * appearance, then a short "what next". Every step can be skipped; nothing here is required.
 */
export function Welcome({ onDone }: Props) {
  const [step, setStep] = useState<Step>(() => storedStep() ?? "language");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [trialMode, setTrialMode] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [serverSaved, setServerSaved] = useState(false);
  const formId = useId();

  useEffect(() => storeStep(step), [step]);
  useEffect(() => {
    // Without the current settings the fields start from sensible defaults.
    const settingsLoad = settingsApi.get().then(setSettings, () => undefined);
    const summaryLoad = api.summary().then((summary) => setTrialMode(summary.trial), () => undefined);
    void Promise.all([settingsLoad, summaryLoad]).finally(() => setLoaded(true));
  }, []);

  const go = (next: Step) => setStep(next);
  const saved = (next: Settings) => {
    setSettings(next);
    setServerSaved(true);
    go("appearance");
  };
  const finish = (destination?: WelcomeDestination) => {
    const { theme, accent } = getAppearance();
    // The look chosen here becomes the default for other devices too; best effort.
    void settingsApi.patch({ theme, accent }).catch(() => undefined);
    if (destination) {
      // The shell is not mounted yet. Its existing launch request opens the app when it is ready.
      const url = new URL(location.href);
      const settingsPage = destination === "backups" || destination === "tutorials";
      if (settingsPage) openSettingsPage(destination);
      url.searchParams.set("open", settingsPage ? "settings" : destination);
      history.replaceState(history.state, "", url);
    }
    storeStep(null);
    onDone();
  };
  const index = STEPS.indexOf(step);

  return (
    <div className="centered-screen">
      <Wallpaper />
      <section className={cx(styles.card, "sq")} aria-labelledby={`${formId}-title`}>
        <header className={styles.header}>
          <Logo size={44} />
          <ol className={styles.dots} aria-label={t("welcome.progress", { step: index + 1, total: STEPS.length })}>
            {STEPS.map((s, i) => (
              <li key={s} className={cx(styles.dot, i <= index && styles.dotOn)} />
            ))}
          </ol>
        </header>
        <h1 id={`${formId}-title`} className={styles.title}>{t(`welcome.${step}.title`)}</h1>
        <p className={styles.subtitle}>{t(`welcome.${step}.subtitle`)}</p>
        <div className={styles.body}>
          {step === "appearance" ? (
            <AppearanceStep />
          ) : (
            <div className={styles.pad}>
              {step === "language" && <LanguageStep onNext={() => go("server")} onBusy={setBusy} />}
              {step === "server" &&
                (loaded ? (
                  <ServerStep settings={settings} trialMode={trialMode} saved={serverSaved} formId={formId} onSaved={saved} onBusy={setBusy} />
                ) : (
                  <Spinner label={t("welcome.loading")} />
                ))}
              {step === "done" && <DoneStep onChoose={finish} />}
            </div>
          )}
        </div>
        <footer className={styles.footer}>
          {index > 0 && step !== "done" && <Button disabled={busy} onClick={() => go(previousStep(step))}>{t("common.back")}</Button>}
          <span className={styles.spacer} />
          {step !== "done" && (
            <Button variant="plain" disabled={busy} onClick={() => go(nextStep(step))}>{t("welcome.skip")}</Button>
          )}
          {step === "server" && <Button variant="primary" type="submit" form={formId} disabled={busy || !loaded}>{t("welcome.continue")}</Button>}
          {step === "appearance" && <Button variant="primary" onClick={() => go("done")}>{t("welcome.continue")}</Button>}
          {step === "done" && <Button variant="primary" onClick={() => finish()}>{t("welcome.start")}</Button>}
        </footer>
      </section>
    </div>
  );
}
