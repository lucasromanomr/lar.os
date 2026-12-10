import type { StoreAppSummaryDto } from "@/api/apps";
import { AppIcon } from "@/design";
import { GetButton } from "./GetButton";
import { appGlyph, categoryName } from "./logic";
import storeStyles from "./Store.module.css";
import styles from "./Featured.module.css";

/** Large editorial card of the Discover page: a tinted art panel, the app's name and its button. */
export function FeaturedCard({ app, onOpen }: { app: StoreAppSummaryDto; onOpen: (id: string) => void }) {
  const glyph = appGlyph(app.category);
  return (
    <div className={`${styles.card} sq`} data-tone={glyph.tone}>
      <button type="button" className={styles.main} onClick={() => onOpen(app.id)}>
        <span className={styles.art}>
          {app.thumbnail ? (
            <img src={app.thumbnail} alt="" loading="lazy" />
          ) : (
            <span className={styles.icon}>
              <AppIcon icon={glyph.icon} tone={glyph.tone} size={80} src={app.icon || null} />
            </span>
          )}
        </span>
        <span className={styles.text}>
          <span className={styles.eyebrow}>{categoryName(app.category)}</span>
          <span className={styles.name}>{app.name}</span>
          <span className={styles.tagline}>{app.tagline}</span>
        </span>
      </button>
      <span className={styles.get}>
        <GetButton app={app} />
      </span>
    </div>
  );
}

/** The featured cards as a shelf that scrolls sideways and snaps to each card. */
export function FeaturedShelf({ apps, onOpen }: { apps: readonly StoreAppSummaryDto[]; onOpen: (id: string) => void }) {
  return (
    <div className={`${storeStyles.shelf} ${styles.row}`}>
      {apps.map((app) => (
        <FeaturedCard key={app.id} app={app} onOpen={onOpen} />
      ))}
    </div>
  );
}
