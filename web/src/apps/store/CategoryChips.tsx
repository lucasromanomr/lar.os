import { useSavedApps } from "./SavedApps";
import { Download, FolderPin, Layers, LayoutGrid, Package } from "@/design/icons";
import type { IconComponent } from "@/design/icons";
import type { StoreCategoryDto } from "@/api/apps";
import { AppIcon, type Tone } from "@/design";
import { t } from "@/i18n";
import { categoryGlyph, categoryName } from "./logic";
import type { StoreView } from "./view";
import storeStyles from "./Store.module.css";
import styles from "./Tile.module.css";

type Props = {
  categories: readonly StoreCategoryDto[];
  counts: { installed: number; updates: number };
  onNavigate: (view: StoreView) => void;
};

type Chip = { key: string; label: string; icon: IconComponent; tone: Tone; count: number | undefined; view: StoreView };

/**
 * The store's own lists (every app, saved, installed, updates, sources) and every category as pills on one row
 * that scrolls sideways, for layouts without the sidebar.
 */
export function CategoryChips({ categories, counts, onNavigate }: Props) {
  const saved = useSavedApps();
  const chips: Chip[] = [
    { key: "all", label: t("apps.store.all"), icon: LayoutGrid, tone: "indigo", count: undefined, view: { kind: "all" } },
    { key: "saved", label: t("apps.store.saved"), icon: FolderPin, tone: "purple", count: saved.items.length || undefined, view: { kind: "saved" } },
    { key: "installed", label: t("apps.store.installed"), icon: Package, tone: "green", count: counts.installed, view: { kind: "installed" } },
    { key: "updates", label: t("apps.store.updates"), icon: Download, tone: "orange", count: counts.updates, view: { kind: "updates" } },
    { key: "sources", label: t("apps.store.sources"), icon: Layers, tone: "graphite", count: undefined, view: { kind: "sources" } },
    ...categories.map((c): Chip => ({ key: `category:${c.name}`, label: categoryName(c.name), ...categoryGlyph(c.name), count: c.count, view: { kind: "category", name: c.name } })),
  ];
  return (
    <ul className={`${storeStyles.shelf} ${styles.chips}`} aria-label={t("apps.store.categories")}>
      {chips.map((c) => (
        <li key={c.key}>
          <button type="button" className={styles.chip} onClick={() => onNavigate(c.view)}>
            <AppIcon icon={c.icon} tone={c.tone} size={24} />
            <span>{c.label}</span>
            {c.count !== undefined && <span className={styles.count}>{c.count}</span>}
          </button>
        </li>
      ))}
    </ul>
  );
}
