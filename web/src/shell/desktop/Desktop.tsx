import { useCallback, useMemo, useRef, useState } from "react";
import { useOpenAppRequests } from "@/apps/openRequests";
import { findApp } from "@/apps/registry";
import { openSettingsPage } from "@/apps/settings/navigation";
import { t } from "@/i18n";
import { Isolate } from "../common/Isolate";
import { Wallpaper } from "../common/Wallpaper";
import { useServerSettings } from "../common/useServerSettings";
import { useSummary } from "../common/useSummary";
import type { ShellProps } from "../Shell";
import { overviewLayout } from "../wm/overview";
import type { DragPreview } from "../wm/snapBar";
import { ClockPill } from "./ClockPill";
import { DesktopItems } from "./DesktopItems";
import { Dock } from "./dock/Dock";
import { Launcher } from "./launcher/Launcher";
import { useLinks } from "../common/links/linksStore";
import { GlobalSearch } from "../common/search/GlobalSearch";
import { MissionControl } from "./mission/MissionControl";
import { useMissionControl } from "./mission/useMissionControl";
import { SnapBar } from "./SnapBar";
import { SnapPreview } from "./SnapPreview";
import { StatusPill } from "./StatusPill";
import { useDesktopShortcuts } from "./useDesktopShortcuts";
import { useWindowManager } from "./useWindowManager";
import { useWorkspaceBounds } from "./useWorkspaceBounds";
import { Grabber } from "./immersive/Grabber";
import { useImmersive } from "./immersive/useImmersive";
import { DesktopBackdrop } from "./widgets/DesktopBackdrop";
import { Window } from "./window/Window";
import styles from "./Desktop.module.css";

/** The computer layout: wallpaper, widgets, free-floating windows, Dock and clock. */
export function Desktop({ user, onSignOut }: ShellProps) {
  const workspace = useRef<HTMLDivElement>(null);
  const bounds = useWorkspaceBounds(workspace);
  const wm = useWindowManager(bounds);
  const summary = useSummary();
  const settings = useServerSettings();
  const [preview, setPreview] = useState<DragPreview | null>(null);
  const [launcher, setLauncher] = useState(false);
  const mission = useMissionControl();
  // Mission Control closes the launcher (adjusting state during render, no effect needed).
  if (mission.active && launcher) setLauncher(false);
  const { links } = useLinks();
  const { snap } = wm;
  const immersive = useImmersive(wm.top, mission.active, useCallback((id: string) => snap(id, "maximize"), [snap]));
  useDesktopShortcuts(wm);

  // Tiles only for windows on screen, in opening order so they keep their places.
  const windows = wm.state.windows;
  const tiles = useMemo(() => (mission.active && bounds ? overviewLayout(windows.filter((w) => !w.minimized), bounds) : []), [mission.active, bounds, windows]);

  // Opening an app from anywhere (launcher, menu, palette) dismisses the launcher and leaves
  // Mission Control, so the window shows in front instead of under them or as a tile.
  const { open: openWindow } = wm;
  const { active: missionActive, hide: hideMission } = mission;
  const { closeDock } = immersive;
  const open = useCallback((id: string) => {
    setLauncher(false);
    closeDock();
    if (missionActive) hideMission();
    openWindow(id);
  }, [missionActive, hideMission, openWindow, closeDock]);

  useOpenAppRequests(open);

  return (
    <div className={styles.desktop} data-immersive={immersive.active ? "" : undefined} data-dock-shown={immersive.dockShown ? "" : undefined}>
      <Wallpaper />
      <DesktopBackdrop />
      <div className={styles.topBar} inert={immersive.active}>
        <StatusPill hostname={settings?.name ?? summary?.hostname ?? ""} online={summary !== null} />
        <Isolate name="clock">
          <ClockPill
            username={user.username}
            onAbout={() => open("about")}
            onSettings={() => open("settings")}
            onRemoteAccess={() => {
              openSettingsPage("remote");
              open("settings");
            }}
            onSignOut={onSignOut}
          />
        </Isolate>
      </div>
      <DesktopItems links={links} summary={summary} />
      <div ref={workspace} className={styles.workspace} aria-label={t("shell.desktop")} onPointerDownCapture={immersive.dockShown ? immersive.hideDock : undefined}>
        {bounds && <SnapPreview zone={preview?.zone ?? null} bounds={bounds} />}
        {bounds && <SnapBar bounds={bounds} visible={preview?.bar ?? false} active={preview?.cell ?? null} />}
        {mission.active && <MissionControl tiles={tiles} onClose={mission.hide} />}
        {bounds &&
          wm.state.windows.map((win) => {
            const app = findApp(win.id);
            return app ? (
              <Window
                key={win.id}
                win={win}
                app={app}
                wm={wm}
                bounds={bounds}
                focused={wm.top?.id === win.id}
                workspace={workspace}
                onPreview={setPreview}
                tile={tiles.find((tile) => tile.id === win.id)}
                gliding={mission.phase !== "off"}
                onPick={(element) => {
                  wm.focus(win.id);
                  mission.pick(element);
                }}
              />
            ) : null;
          })}
      </div>
      <div className={styles.bottomBar}>
        <Isolate name="dock">
          <Dock
            wm={wm}
            launcherOpen={launcher}
            onLauncher={() => setLauncher((v) => !v)}
            missionOpen={mission.active}
            onMission={mission.toggle}
          />
        </Isolate>
      </div>
      {immersive.active && !immersive.dockShown && !launcher && <Grabber onShow={immersive.showDock} />}
      {launcher && <Launcher onOpen={open} onClose={() => setLauncher(false)} />}
      <GlobalSearch openApp={open} showMissionControl={mission.show} signOut={onSignOut} />
    </div>
  );
}
