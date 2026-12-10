import { Globe } from "@/design/icons";
import { AppIcon, ListGroup, ListRow, Segmented } from "@/design";
import { type LanguagePreference, languagePreference, setLanguagePreference, t } from "@/i18n";
import { patchServerSettings } from "@/shell/common/serverSettings";

/** Language names are written in their own language, so anyone can find theirs. */
const OPTIONS: ReadonlyArray<{ value: LanguagePreference; label: string }> = [
  { value: "auto", label: "Auto" },
  { value: "en", label: "English" },
  { value: "pt-BR", label: "Português" },
];

/**
 * A fixed language is also stored on the server (the default for new devices and for anything the
 * server writes); "auto" only lives in this browser. The page reloads once the server answered.
 */
async function choose(preference: LanguagePreference): Promise<void> {
  if (preference !== "auto") await patchServerSettings({ language: preference }).catch(() => {});
  setLanguagePreference(preference);
}

/** Language of the interface: follow the browser, or pick English or Portuguese. */
export function LanguageGroup() {
  return (
    <ListGroup footer={t("settings.language.hint")}>
      <ListRow
        leading={<AppIcon icon={Globe} tone="cyan" size={30} />}
        title={t("settings.language")}
        trailing={<Segmented label={t("settings.language")} options={OPTIONS} value={languagePreference} onChange={(p) => void choose(p)} />}
      />
    </ListGroup>
  );
}
