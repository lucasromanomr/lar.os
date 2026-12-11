import { CircleMinus } from "@/design/icons";
import type { AppManifest } from "@/apps/types";
import { cx } from "@/design";
import { t } from "@/i18n";
import { removeFromDock } from "./homeApps";
import { leftHomeDock } from "./homeDockDrop";
import { move } from "./homeLayout";
import { updateHome } from "./homeStore";
import { AppTile } from "./AppTile";
import { useReorder } from "./useReorder";
import edit from "./HomeEdit.module.css";
import styles from "../Handheld.module.css";

type Props = { apps: readonly AppManifest[]; onOpen: (id: string) => void; editing: boolean; onEditHome: () => void };

/**
 * The Dock, always at the bottom of the home screen. Its apps leave the home pages. A long press
 * offers Remove from Dock; while editing they wiggle, drag to reorder, go back to the pages when
 * pulled up out of the Dock, and the badge takes one out. Home icons dropped on it come in.
 */
export function HomeDock({ apps, onOpen, editing, onEditHome }: Props) {
  const ids = apps.map((app) => app.id);
  const takeOut = (id: string) => updateHome((layout) => removeFromDock(layout, ids, id));
  const sort = useReorder(
    (from, to) => updateHome((layout) => ({ ...layout, dock: move(ids, from, to) })),
    // Pulled up out of the Dock: back to the home pages.
    (from, _x, y) => {
      const id = ids[from];
      if (id === undefined || !leftHomeDock(y)) return false;
      takeOut(id);
      return true;
    },
  );
  return (
    <nav className={`${styles.dock} material sq`} aria-label={t("shell.dock")} data-home-dock="">
      <ul className={cx(styles.grid, styles.dockRow)} aria-label={t("shell.dock")} data-sorting={sort.dragging !== null || undefined}>
        {apps.map((app, index) => (
          <li
            key={app.id}
            data-home-dock-item=""
            className={cx(editing && edit.wiggle, editing && edit.icon, sort.dragging === index && edit.lifted)}
            onPointerDown={editing ? sort.begin(index) : undefined}
          >
            <AppTile
              app={app}
              onOpen={onOpen}
              compact
              editing={editing}
              onEditHome={onEditHome}
              actions={[{ label: t("home.removeFromDock"), icon: <CircleMinus />, onSelect: () => takeOut(app.id) }]}
              remove={{ label: t("home.removeFromDockNamed", { name: t(app.titleKey) }), onRemove: () => takeOut(app.id) }}
            />
          </li>
        ))}
        {apps.length === 0 && <li className={styles.dockEmpty}>{t("home.dockEmpty")}</li>}
      </ul>
    </nav>
  );
}
