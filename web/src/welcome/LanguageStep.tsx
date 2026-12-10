import { Check } from "@/design/icons";
import { useEffect, useRef, useState } from "react";
import { type Locale, locale, rememberLanguage, setLanguagePreference, t } from "@/i18n";
import { settingsApi } from "@/api/settings";
import { storeStep } from "./steps";
import styles from "./Welcome.module.css";

/** Each language named in itself, so anyone can find theirs. */
const LANGUAGES: ReadonlyArray<{ value: Locale; label: string }> = [
  { value: "en", label: "English" },
  { value: "pt-BR", label: "Português (Brasil)" },
];

/**
 * First step: the language of the interface. Picking another one saves it on the server (the
 * default for new devices) and in this browser, then reloads into the next step. The choices are
 * plain buttons that move on at once, so the current language is marked with `aria-current`.
 * While the save runs the wizard is busy (Skip is off), so its answer cannot land on another step.
 */
export function LanguageStep({ onNext, onBusy }: { onNext: () => void; onBusy: (busy: boolean) => void }) {
  const [saving, setSaving] = useState(false);
  const left = useRef(false);
  useEffect(() => {
    left.current = false;
    return () => {
      left.current = true;
    };
  }, []);

  const choose = async (value: Locale) => {
    setSaving(true);
    onBusy(true);
    // Best effort: a failure here still switches this browser; the server can be set later.
    await settingsApi.patch({ language: value }).catch(() => undefined);
    if (left.current) return;
    // Record the explicit choice even when it matches the detected language.
    if (value === locale) {
      rememberLanguage(value);
      setSaving(false);
      onBusy(false);
      return onNext();
    }
    storeStep("server");
    setLanguagePreference(value); // reloads the page
  };
  return (
    <div role="group" aria-label={t("welcome.language.title")} className={styles.choices}>
      {LANGUAGES.map(({ value, label }) => (
        <button
          key={value}
          type="button"
          aria-current={value === locale ? "true" : undefined}
          lang={value}
          disabled={saving}
          className={`${styles.choice} sq`}
          onClick={() => void choose(value)}
        >
          <span>{label}</span>
          {value === locale && <Check aria-hidden="true" />}
        </button>
      ))}
    </div>
  );
}
