import type { StoreAppSummaryDto } from "@/api/apps";
import { AppIcon } from "@/design";
import { GetButton } from "./GetButton";
import { appGlyph } from "./logic";
import styles from "./Store.module.css";

/** One app in a list or grid: logo, name, tagline and the Get/Open button. */
export function AppTile({ app, onOpen }: { app: StoreAppSummaryDto; onOpen: (id: string) => void }) {
  const glyph = appGlyph(app.category);
  return (
    <li className={styles.tile}>
      <button type="button" className={styles.tileMain} onClick={() => onOpen(app.id)}>
        <AppIcon icon={glyph.icon} tone={glyph.tone} size={56} src={app.icon || null} />
        <span className={styles.tileText}>
          <span className={styles.tileName}>{app.name}</span>
          <span className={styles.tileTagline}>{app.tagline || app.developer}</span>
        </span>
      </button>
      <GetButton app={app} />
    </li>
  );
}

/** Apps as a responsive grid of tiles. */
export function AppGrid({ apps, onOpen }: { apps: readonly StoreAppSummaryDto[]; onOpen: (id: string) => void }) {
  return (
    <ul className={styles.grid}>
      {apps.map((app) => (
        <AppTile key={app.id} app={app} onOpen={onOpen} />
      ))}
    </ul>
  );
}
