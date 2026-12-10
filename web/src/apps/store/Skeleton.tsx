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
            <span key={i} className={`${styles.ghost} ${styles.card} sq`} />
          ))}
        </div>
      )}
      <ul className={tile.grid} aria-hidden="true">
        {Array.from({ length: count }, (_, i) => (
          <li key={`s${i}`} className={tile.tile}>
            <span className={`${styles.ghost} ${styles.icon} sq`} />
            <span className={styles.lines}>
              <span className={`${styles.ghost} ${styles.line}`} />
              <span className={`${styles.ghost} ${styles.lineShort}`} />
            </span>
            <span className={`${styles.ghost} ${styles.pill}`} />
          </li>
        ))}
      </ul>
    </div>
  );
}
