import { appTitle, findApp } from "@/apps/registry";
import { t } from "@/i18n";
import type { Tile } from "../../wm/overview";
import styles from "./MissionControl.module.css";

type Props = { tiles: Tile[]; onClose: () => void };

/**
 * The layer behind the shrunk windows: a dimmed backdrop that leaves Mission Control when
 * clicked, and each app's name under its tile. The windows themselves move into place.
 */
export function MissionControl({ tiles, onClose }: Props) {
  return (
    <>
      <button type="button" className={styles.backdrop} aria-label={t("mission.close")} onClick={() => onClose()} />
      {/* Not a direct workspace child, so the workspace's `> *` pointer rule leaves these alone. */}
      <div className={styles.decorations}>
        {tiles.length === 0 && <p className={styles.empty}>{t("mission.empty")}</p>}
        {tiles.map((tile) => {
          const app = findApp(tile.id);
          return app ? (
            <span
              key={tile.id}
              className={styles.label}
              style={{ transform: `translate(${tile.rect.x}px, ${tile.rect.y + tile.rect.h + 8}px)`, width: tile.rect.w }}
            >
              {appTitle(app)}
            </span>
          ) : null;
        })}
      </div>
    </>
  );
}
