import en from "./en.json";
import ptBR from "./pt-BR.json";

export type MessageKey = keyof typeof en;
export type Locale = "pt-BR" | "en";
export type Catalog = Partial<Record<string, string>>;
export type Vars = Record<string, string | number>;

const catalogs: Record<Locale, Catalog> = { "pt-BR": ptBR, en };

/** Portuguese for any `pt*` browser language, English otherwise. */
export function pickLocale(language: string | undefined): Locale {
  return language?.toLowerCase().startsWith("pt") ? "pt-BR" : "en";
}

/** Looks the key up in `primary`, then in `fallback`, then gives the key itself back. */
export function translate(primary: Catalog, fallback: Catalog, key: string, vars?: Vars): string {
  const text = primary[key] ?? fallback[key] ?? key;
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in vars ? String(vars[name]) : match,
  );
}

/** The user's choice: a fixed language, or "auto" to follow the browser. */
export type LanguagePreference = Locale | "auto";
const LANGUAGE_KEY = "lar.language";

/** Reads the stored choice; anything unknown means "auto". */
export function parseLanguagePreference(raw: string | null): LanguagePreference {
  return raw === "en" || raw === "pt-BR" ? raw : "auto";
}

function readStoredLanguage(): string | null {
  try {
    return globalThis.localStorage?.getItem(LANGUAGE_KEY) ?? null;
  } catch {
    return null; // storage blocked: follow the browser
  }
}

export const languagePreference: LanguagePreference = parseLanguagePreference(readStoredLanguage());

/** The UI language, fixed for the page's lifetime: English and Portuguese (Brazil) for now. */
export const locale: Locale =
  languagePreference === "auto" ? pickLocale(globalThis.navigator?.language) : languagePreference;

/** Saves the preference for the next load; false when the browser refuses storage. */
export function rememberLanguage(preference: LanguagePreference): boolean {
  try {
    if (preference === "auto") localStorage.removeItem(LANGUAGE_KEY);
    else localStorage.setItem(LANGUAGE_KEY, preference);
    return true;
  } catch {
    return false;
  }
}

/** Stores the choice and reloads, since every string is read once at render time. */
export function setLanguagePreference(preference: LanguagePreference): void {
  // Without storage nothing would change after the reload.
  if (rememberLanguage(preference)) location.reload();
}

/** Whether the catalog has `key`, for keys built at run time (such as error codes). */
export function isMessageKey(key: string): key is MessageKey {
  return key in en;
}

export function t(key: MessageKey, vars?: Vars): string {
  return translate(catalogs[locale], catalogs.en, key, vars);
}
