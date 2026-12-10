import { Check } from "lucide-react";
import { type Locale, locale, setLanguagePreference, t } from "@/i18n";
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
 * default for new devices) and in this browser, then reloads into the next step.
 */
export function LanguageStep({ onNext }: { onNext: () => void }) {
  const choose = async (value: Locale) => {
    // Best effort: a failure here still switches this browser; the server can be set later.
    await settingsApi.patch({ language: value }).catch(() => undefined);
    if (value === locale) return onNext();
    storeStep("server");
    setLanguagePreference(value);
  };
  return (
    <div role="radiogroup" aria-label={t("welcome.language.title")} className={styles.choices}>
      {LANGUAGES.map(({ value, label }) => (
        <button
          key={value}
          type="button"
          role="radio"
          aria-checked={value === locale}
          lang={value}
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
