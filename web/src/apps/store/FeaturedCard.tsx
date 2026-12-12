import type { StoreAppSummaryDto } from "@/api/apps";
import { AppTile } from "./AppTile";
import storeStyles from "./Store.module.css";
import styles from "./Featured.module.css";

/** The same installable cards as in the grid, enlarged on a snapping shelf. */
export function FeaturedShelf({ apps, onOpen }: { apps: readonly StoreAppSummaryDto[]; onOpen: (id: string) => void }) {
  return (
    <ul className={`${storeStyles.shelf} ${styles.row}`}>
      {apps.map((app, index) => (
        <AppTile key={app.id} app={app} index={index} onOpen={onOpen} />
      ))}
    </ul>
  );
}
