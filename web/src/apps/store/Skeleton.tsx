import { t } from "@/i18n";
import styles from "./Store.module.css";

/** Grey placeholder tiles while a list loads, so the layout does not jump. */
export function Skeleton({ count = 6 }: { count?: number }) {
  return (
    <div className={styles.page} role="status" aria-label={t("common.loading")}>
      <ul className={styles.grid}>
        {Array.from({ length: count }, (_, i) => (
          <li key={`s${i}`} className={styles.tile} aria-hidden="true">
            <span className={`${styles.ghostIcon} sq`} />
            <span className={styles.tileText}>
              <span className={styles.ghostLine} />
              <span className={styles.ghostLineShort} />
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
