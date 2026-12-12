import { Globe } from "@/design/icons";
import { useState } from "react";
import { AppIcon, ListGroup, ListRow, Segmented } from "@/design";
import { type LanguagePreference, languagePreference, setLanguagePreference, t } from "@/i18n";
import { patchServerSettings } from "@/shell/common/serverSettings";
import { errorMessageKey } from "./errorMessage";
import styles from "./general/General.module.css";

/** Language names are written in their own language, so anyone can find theirs. */
const OPTIONS: ReadonlyArray<{ value: LanguagePreference; label: string }> = [
  { value: "auto", label: "Auto" },
  { value: "en", label: "English" },
  { value: "pt-BR", label: "Português" },
];

/**
 * Language of the interface: follow the browser, or pick English or Portuguese. A fixed language
 * is also stored on the server (the default for new devices and for anything the server writes);
 * "auto" only lives in this browser. The page reloads once the server accepted it; a refused
 * change keeps the current language and says why.
 */
export function LanguageGroup() {
  const [error, setError] = useState<string | null>(null);
  const choose = async (preference: LanguagePreference) => {
    setError(null);
    try {
      if (preference !== "auto") await patchServerSettings({ language: preference });
      setLanguagePreference(preference);
    } catch (cause) {
      setError(t(errorMessageKey(cause)));
    }
  };
  return (
    <ListGroup anchor="settings.language" footer={error ? <span className={styles.error}>{error}</span> : t("settings.language.hint")}>
      <ListRow
        leading={<AppIcon icon={Globe} tone="cyan" size={30} />}
        title={t("settings.language")}
        trailing={<Segmented label={t("settings.language")} options={OPTIONS} value={languagePreference} onChange={(p) => void choose(p)} />}
      />
    </ListGroup>
  );
}
