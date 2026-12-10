import type { AppManifest } from "@/apps/types";
import { cx } from "@/design";
import { AppTile } from "./home/AppTile";
import styles from "./Handheld.module.css";

type Props = { apps: readonly AppManifest[]; onOpen: (id: string) => void; label: string; compact?: boolean };

/** A row or grid of app icons; `compact` is the Dock row (no names, one line). */
export function AppGrid({ apps, onOpen, label, compact }: Props) {
  return (
    <ul className={cx(styles.grid, compact && styles.dockRow)} aria-label={label}>
      {apps.map((app) => (
        <li key={app.id}>
          <AppTile app={app} onOpen={onOpen} compact={compact} />
        </li>
      ))}
    </ul>
  );
}
