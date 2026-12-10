import type { StoreAppSummaryDto } from "@/api/apps";
import { GetButton } from "./GetButton";
import { StoreAppIcon } from "./StoreAppIcon";
import styles from "./Store.module.css";

/** One app in a list or grid: logo, name, tagline and the Get/Open button. */
export function AppTile({ app, onOpen }: { app: StoreAppSummaryDto; onOpen: (id: string) => void }) {
  return (
    <li className={styles.tile}>
      <button type="button" className={styles.tileMain} onClick={() => onOpen(app.id)}>
        <StoreAppIcon src={app.icon || null} category={app.category} size={56} />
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
