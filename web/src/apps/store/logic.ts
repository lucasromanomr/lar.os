import en from "@/i18n/en.json";
import { t, type MessageKey } from "@/i18n";
import { Bot, Briefcase, CircleDollarSign, Code, Film, Gamepad2, House, LayoutGrid, MessagesSquare, Network, Package, Shield, Wrench } from "@/design/icons";
import type { IconComponent } from "@/design/icons";
import type { AppDto } from "@/api/apps";
import type { Tone } from "@/design";

export type Glyph = { icon: IconComponent; tone: Tone };

// Catalog categories name a Material Design icon; we draw our own glyph per category instead.
const BY_CATEGORY: Record<string, Glyph> = {
  media: { icon: Film, tone: "pink" },
  productivity: { icon: Briefcase, tone: "blue" },
  home: { icon: House, tone: "orange" },
  networking: { icon: Network, tone: "teal" },
  ai: { icon: Bot, tone: "purple" },
  finance: { icon: CircleDollarSign, tone: "green" },
  social: { icon: MessagesSquare, tone: "cyan" },
  developer: { icon: Code, tone: "graphite" },
  utilities: { icon: Wrench, tone: "graphite" },
  security: { icon: Shield, tone: "red" },
  games: { icon: Gamepad2, tone: "indigo" },
  gaming: { icon: Gamepad2, tone: "indigo" },
};

/** Glyph and colour for a category; unknown ones get a neutral grid. */
export function categoryGlyph(category: string): Glyph {
  return BY_CATEGORY[category.trim().toLowerCase()] ?? { icon: LayoutGrid, tone: "graphite" };
}

/** Glyph for an app without a logo: its category's, or a package. */
export function appGlyph(category: string | undefined): Glyph {
  return category ? categoryGlyph(category) : { icon: Package, tone: "blue" };
}

/**
 * Installed apps by the store id they came from, so a store page can tell "Get" from "Open".
 * Apps installed another way still match when their own id equals the store id.
 */
export function installedByStoreId(apps: readonly AppDto[]): Map<string, AppDto> {
  const map = new Map<string, AppDto>();
  for (const app of apps) map.set(app.id, app);
  for (const app of apps) if (app.source.kind === "store") map.set(app.source.storeId, app);
  return map;
}

/** Trimmed search text, or `undefined` when there is nothing worth asking the server. */
export function searchTerm(raw: string): string | undefined {
  const term = raw.trim();
  return term.length >= 2 ? term : undefined;
}

/** Description split into paragraphs on blank lines. */
export function paragraphs(text: string): string[] {
  return text
    .split(/\n\s*\n/)
    .map((p) => p.trim())
    .filter(Boolean);
}

/** A catalog category (English, from the catalog) in the UI language; unknown ones stay as they are. */
export function categoryName(category: string): string {
  const key = `apps.store.cat.${category.trim().toLowerCase().replace(/\s+/g, "-")}`;
  return key in en ? t(key as MessageKey) : category;
}
