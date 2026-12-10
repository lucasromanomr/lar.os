import { LayoutGrid, PanelsTopLeft } from "@/design/icons";
import { APPS, findApp } from "@/apps/registry";
import type { AppManifest } from "@/apps/types";
import { t } from "@/i18n";
import { MiniPlayer } from "../../common/player";
import type { WindowManager } from "../useWindowManager";
import { DockItem } from "./DockItem";
import styles from "./Dock.module.css";

/** Pinned apps first, then any other open app, in the order it was opened. */
export function dockApps(openIds: readonly string[]): AppManifest[] {
  const pinned = APPS.filter((app) => app.pinned);
  const extra = openIds.filter((id) => !pinned.some((app) => app.id === id)).map(findApp);
  return [...pinned, ...extra.filter((app): app is AppManifest => app !== undefined)];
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
  const open = wm.state.windows;
  return (
    <nav className={`${styles.dock} material sq`} aria-label={t("shell.dock")}>
      <button
        type="button"
        className={styles.launcher}
        aria-label={t("shell.launcher")}
        aria-expanded={launcherOpen}
        title={t("shell.launcher")}
        onClick={onLauncher}
      >
        <LayoutGrid aria-hidden="true" />
      </button>
      <button
        type="button"
        className={styles.launcher}
        aria-label={t("mission.title")}
        aria-pressed={missionOpen}
        title={t("mission.hint")}
        onClick={onMission}
      >
        <PanelsTopLeft aria-hidden="true" />
      </button>
      <span className={styles.divider} aria-hidden="true" />
      <ul className={styles.items}>
        {dockApps(open.map((w) => w.id)).map((app) => {
          const win = open.find((w) => w.id === app.id);
          const active = wm.top?.id === app.id;
          const activate = () => {
            if (!win) wm.open(app.id);
            else if (active) wm.minimize(app.id);
            else wm.focus(app.id);
          };
          return (
            <DockItem key={app.id} app={app} running={Boolean(win)} active={active} onActivate={activate} onShow={() => wm.open(app.id)} onClose={() => wm.close(app.id)} />
          );
        })}
      </ul>
      <MiniPlayer />
    </nav>
  );
}
