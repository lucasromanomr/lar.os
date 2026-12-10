import { Globe } from "lucide-react";
import { AppIcon, ListGroup, ListRow, Segmented } from "@/design";
import { type LanguagePreference, languagePreference, setLanguagePreference, t } from "@/i18n";

/** Language names are written in their own language, so anyone can find theirs. */
const OPTIONS: ReadonlyArray<{ value: LanguagePreference; label: string }> = [
  { value: "auto", label: "Auto" },
  { value: "en", label: "English" },
  { value: "pt-BR", label: "Português" },
];

/** Language of the interface: follow the browser, or pick English or Portuguese. */
export function LanguageGroup() {
  return (
    <ListGroup footer={t("settings.language.hint")}>
      <ListRow
        leading={<AppIcon icon={Globe} tone="cyan" size={30} />}
        title={t("settings.language")}
        trailing={<Segmented label={t("settings.language")} options={OPTIONS} value={languagePreference} onChange={setLanguagePreference} />}
      />
    </ListGroup>
  );
}
