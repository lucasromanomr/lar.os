import { LayoutGrid, PanelsTopLeft } from "@/design/icons";
import { useRef } from "react";
import { findApp } from "@/apps/registry";
import type { AppManifest } from "@/apps/types";
import { t } from "@/i18n";
import { MiniPlayer } from "../../common/player";
import type { WindowManager } from "../useWindowManager";
import { useReorder } from "../../handheld/home/useReorder";
import { moveKept, updateDock, useKept } from "./dockStore";
import { DockItem } from "./DockItem";
import styles from "./Dock.module.css";

/** The kept apps first (the pinned ones until the Dock is edited), then any other open app, in the order it was opened. */
export function dockApps(openIds: readonly string[], kept: readonly string[]): AppManifest[] {
  const ids = [...kept, ...openIds.filter((id) => !kept.includes(id))];
  return ids.map(findApp).filter((app): app is AppManifest => app !== undefined);
}

type Props = {
  wm: WindowManager;
  onLauncher: () => void;
  launcherOpen: boolean;
  onMission: () => void;
  missionOpen: boolean;
};

/** Glass bar at the bottom centre: the launcher and Mission Control buttons, then the apps. */
export function Dock({ wm, onLauncher, launcherOpen, onMission, missionOpen }: Props) {
  const once = useOncePerPress();
  const open = wm.state.windows;
  const { kept, toggle } = useKept();
  const apps = dockApps(open.map((w) => w.id), kept);
  // Only kept apps reorder; an app that is only running stays after them.
  const sort = useReorder((from, to) => updateDock(kept, (list) => moveKept(list, from, Math.min(to, list.length - 1))));
  return (
    <nav className={`${styles.dock} material sq`} aria-label={t("shell.dock")}>
      <button
        type="button"
        className={styles.launcher}
        aria-label={t("shell.launcher")}
        aria-expanded={launcherOpen}
        title={t("shell.launcher")}
        onClick={() => once(onLauncher)}
      >
        <LayoutGrid aria-hidden="true" />
      </button>
      <button
        type="button"
        className={styles.launcher}
        aria-label={t("mission.title")}
        aria-pressed={missionOpen}
        title={t("mission.hint")}
        onClick={() => once(onMission)}
      >
        <PanelsTopLeft aria-hidden="true" />
      </button>
      <span className={styles.divider} aria-hidden="true" />
      <ul className={styles.items} data-sorting={sort.dragging !== null || undefined}>
        {apps.map((app, index) => {
          const win = open.find((w) => w.id === app.id);
          const active = wm.top?.id === app.id;
          const activate = () => {
            if (!win) wm.open(app.id);
            else if (active) wm.minimize(app.id);
            else wm.focus(app.id);
          };
          return (
            <DockItem
              key={app.id}
              app={app}
              running={Boolean(win)}
              active={active}
              onActivate={() => !sort.dragged() && activate()}
              onShow={() => wm.open(app.id)}
              onClose={() => wm.close(app.id)}
              kept={{
                on: kept.includes(app.id),
                toggle: () => toggle(app.id),
              }}
              lifted={sort.dragging === index}
              onPointerDown={index < kept.length ? sort.begin(index) : undefined}
            />
          );
        })}
      </ul>
      <MiniPlayer />
    </nav>
  );
}

/** Shorter than any deliberate double tap, longer than a click a browser sends twice. */
const PRESS_MS = 350;

/**
 * Runs an action at most once per press. The launcher and Mission Control buttons toggle, so a
 * press delivered twice (seen on touch screens) would open and at once close them again.
 */
function useOncePerPress(): (action: () => void) => void {
  const last = useRef(0);
  return (action) => {
    const now = performance.now();
    if (now - last.current < PRESS_MS) return;
    last.current = now;
    action();
  };
}
