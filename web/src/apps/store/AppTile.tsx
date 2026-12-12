import { useState, type CSSProperties, type ReactNode } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { Card } from "@/design";
import { ShieldAlert } from "@/design/icons";
import { t } from "@/i18n";
import { GetButton } from "./GetButton";
import { categoryName } from "./logic";
import { SELECTION } from "./selection";
import { StoreIcon } from "./StoreIcon";
import styles from "./Tile.module.css";

type Props = {
  app: StoreAppSummaryDto;
  index: number;
  onOpen: (id: string) => void;
  /** Optional setup guide alongside the standard install action. */
  children?: ReactNode;
};

/** One catalog entry. Opening the product page and starting a job are independent actions. */
export function AppTile({ app, index, onOpen, children }: Props) {
  const [failed, setFailed] = useState<string | null>(null);
  const preview = app.thumbnail && app.thumbnail !== failed ? app.thumbnail : null;
  return (
    <Card as="li" padding="sm" aria-label={app.name} className={`${styles.tile} enter-stagger`} style={{ "--i": index } as CSSProperties}>
      <button type="button" className={styles.main} onClick={() => onOpen(app.id)}>
        {preview && (
          <span className={`${styles.preview} sq`}>
            <img src={preview} loading="lazy" decoding="async" alt="" referrerPolicy="no-referrer" onError={() => setFailed(preview)} />
          </span>
        )}
        <span className={styles.identity}>
          <StoreIcon app={app} size={44} />
          <span className={styles.text}>
            <span className={styles.nameRow}>
              <span className={styles.name}>{app.name}</span>
              {app.systemAccess && (
                <span className={styles.access} role="img" aria-label={t("apps.store.systemAccess.badge")} title={t("apps.store.systemAccess.badge")}>
                  <ShieldAlert aria-hidden="true" />
                </span>
              )}
            </span>
            {app.developer && <span className={styles.developer}>{t("apps.store.by", { developer: app.developer })}</span>}
          </span>
        </span>
        {app.tagline && <span className={styles.tagline}>{app.tagline}</span>}
      </button>
      <div className={styles.actions}>
        <span className={styles.meta}>
          <strong>{[app.storeId === SELECTION && t("apps.store.selection.short"), categoryName(app.category)].filter(Boolean).join(" · ")}</strong>
          {app.version && t("apps.store.versionN", { version: app.version })}
        </span>
        <GetButton app={app} />
      </div>
      {children}
    </Card>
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
