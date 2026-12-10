import type { StoreAppSummaryDto } from "@/api/apps";
import { categoryGlyph } from "./logic";
import { StoreAppIcon } from "./StoreAppIcon";
import styles from "./Store.module.css";

/** Large editorial card of the Discover page: thumbnail (or a tinted panel) with the app below. */
export function FeaturedCard({ app, onOpen }: { app: StoreAppSummaryDto; onOpen: (id: string) => void }) {
  const tone = categoryGlyph(app.category).tone;
  return (
    <button type="button" className={`${styles.featured} sq`} onClick={() => onOpen(app.id)}>
      <span className={styles.featuredArt} data-tone={tone}>
        {app.thumbnail ? <img src={app.thumbnail} alt="" loading="lazy" /> : <StoreAppIcon src={app.icon || null} category={app.category} size={84} />}
      </span>
      <span className={styles.featuredText}>
        <span className={styles.eyebrow}>{app.category}</span>
        <span className={styles.featuredName}>{app.name}</span>
        <span className={styles.tileTagline}>{app.tagline}</span>
      </span>
    </button>
  );
}
