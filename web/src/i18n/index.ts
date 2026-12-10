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

export const locale: Locale = pickLocale(globalThis.navigator?.language);

export function t(key: MessageKey, vars?: Vars): string {
  return translate(catalogs[locale], catalogs.en, key, vars);
}
