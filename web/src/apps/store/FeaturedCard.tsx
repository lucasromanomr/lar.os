import type { StoreAppSummaryDto } from "@/api/apps";
import { AppIcon } from "@/design";
import { appGlyph, categoryName } from "./logic";
import styles from "./Store.module.css";

/** Large editorial card of the Discover page: thumbnail (or a tinted panel) with the app below. */
export function FeaturedCard({ app, onOpen }: { app: StoreAppSummaryDto; onOpen: (id: string) => void }) {
  const glyph = appGlyph(app.category);
  return (
    <button type="button" className={`${styles.featured} sq`} onClick={() => onOpen(app.id)}>
      <span className={styles.featuredArt} data-tone={glyph.tone}>
        {app.thumbnail ? <img src={app.thumbnail} alt="" loading="lazy" /> : <AppIcon icon={glyph.icon} tone={glyph.tone} size={84} src={app.icon || null} />}
      </span>
      <span className={styles.featuredText}>
        <span className={styles.eyebrow}>{categoryName(app.category)}</span>
        <span className={styles.featuredName}>{app.name}</span>
        <span className={styles.tileTagline}>{app.tagline}</span>
      </span>
    </button>
  );
}
