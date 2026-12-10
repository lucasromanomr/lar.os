import type { StoreCategoryDto } from "@/api/apps";
import { AppIcon } from "@/design";
import { t } from "@/i18n";
import { categoryGlyph, categoryName } from "./logic";
import storeStyles from "./Store.module.css";
import styles from "./Tile.module.css";

/** Every category as a pill on one row that scrolls sideways (layouts without the sidebar). */
export function CategoryChips({ categories, onOpen }: { categories: readonly StoreCategoryDto[]; onOpen: (name: string) => void }) {
  return (
    <ul className={`${storeStyles.shelf} ${styles.chips}`} aria-label={t("apps.store.categories")}>
      {categories.map((c) => {
        const glyph = categoryGlyph(c.name);
        return (
          <li key={c.name}>
            <button type="button" className={styles.chip} onClick={() => onOpen(c.name)}>
              <AppIcon icon={glyph.icon} tone={glyph.tone} size={24} />
              <span>{categoryName(c.name)}</span>
              <span className={styles.count}>{c.count}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
