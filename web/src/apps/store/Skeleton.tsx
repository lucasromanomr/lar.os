import { Skeleton as Ghost } from "@/design";
import { t } from "@/i18n";
import storeStyles from "./Store.module.css";
import featured from "./Featured.module.css";
import tile from "./Tile.module.css";
import styles from "./Skeleton.module.css";

/** Placeholder tiles (and, on Discover, featured cards) while a list loads, so the layout does not jump. */
export function Skeleton({ count = 6, cards = false }: { count?: number; cards?: boolean }) {
  return (
    <div className={storeStyles.page} role="status" aria-label={t("common.loading")}>
      {cards && (
        <div className={`${storeStyles.shelf} ${featured.row}`} aria-hidden="true">
          {[0, 1, 2].map((i) => (
            <Ghost key={i} shape="block" className={styles.card} />
          ))}
        </div>
      )}
      <ul className={tile.grid} aria-hidden="true">
        {Array.from({ length: count }, (_, i) => (
          <li key={`s${i}`} className={styles.placeholder}>
            <Ghost shape="block" className={styles.icon} />
            <span className={styles.lines}>
              <Ghost width="70%" />
              <Ghost width="45%" />
            </span>
            <Ghost width={64} height="var(--control-sm)" className={styles.pill} />
          </li>
        ))}
      </ul>
    </div>
  );
}
