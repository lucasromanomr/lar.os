import type { AppManifest } from "@/apps/types";
import { AppIcon, cx } from "@/design";
import { t } from "@/i18n";
import styles from "./Handheld.module.css";

type Props = { apps: readonly AppManifest[]; onOpen: (id: string) => void; label: string; compact?: boolean };

/** Grid of app icons with names; `compact` is the Dock row (no names, one line). */
export function AppGrid({ apps, onOpen, label, compact }: Props) {
  return (
    <ul className={cx(styles.grid, compact && styles.dockRow)} aria-label={label}>
      {apps.map((app) => (
        <li key={app.id}>
          <button type="button" className={styles.gridApp} onClick={() => onOpen(app.id)} aria-label={t(app.titleKey)}>
            <AppIcon icon={app.icon} tone={app.tone} size={compact ? 60 : 62} />
            {!compact && <span className={styles.gridLabel}>{t(app.titleKey)}</span>}
          </button>
        </li>
      ))}
    </ul>
  );
}
