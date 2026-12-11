import type { CSSProperties } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { AppIcon } from "@/design";
import { ShieldAlert } from "@/design/icons";
import { t } from "@/i18n";
import { GetButton } from "./GetButton";
import { appGlyph } from "./logic";
import styles from "./Tile.module.css";

/** One app in a list or grid: logo, name (with a shield when it asks for system access), tagline and the Get/Open button. */
export function AppTile({ app, index, onOpen }: { app: StoreAppSummaryDto; index: number; onOpen: (id: string) => void }) {
  const glyph = appGlyph(app.category);
  return (
    <li className={`${styles.tile} sq enter-stagger`} style={{ "--i": index } as CSSProperties}>
      <button type="button" className={styles.main} onClick={() => onOpen(app.id)}>
        <span className={styles.icon}>
          <AppIcon icon={glyph.icon} tone={glyph.tone} size={56} src={app.icon || null} />
        </span>
        <span className={styles.text}>
          <span className={styles.nameRow}>
            <span className={styles.name}>{app.name}</span>
            {app.systemAccess && (
              <span className={styles.access} role="img" aria-label={t("apps.store.systemAccess.badge")} title={t("apps.store.systemAccess.badge")}>
                <ShieldAlert aria-hidden="true" />
              </span>
            )}
          </span>
          <span className={styles.tagline}>{app.tagline || app.developer}</span>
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
      {apps.map((app, i) => (
        <AppTile key={app.id} app={app} index={i} onOpen={onOpen} />
      ))}
    </ul>
  );
}
