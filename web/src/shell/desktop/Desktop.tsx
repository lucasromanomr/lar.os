import { useCallback, useMemo, useRef, useState } from "react";
import { useOpenAppRequests } from "@/apps/openRequests";
import { findApp } from "@/apps/registry";
import { t } from "@/i18n";
import { Isolate } from "../common/Isolate";
import { Wallpaper } from "../common/Wallpaper";
import { useServerSettings } from "../common/useServerSettings";
import { useSummary } from "../common/useSummary";
import type { ShellProps } from "../Shell";
import { overviewLayout } from "../wm/overview";
import type { DragPreview } from "../wm/snapBar";
import { ClockPill } from "./ClockPill";
import { Dock } from "./dock/Dock";
import { Launcher } from "./launcher/Launcher";
import { DesktopIcons } from "./icons/DesktopIcons";
import { DesktopLinks } from "./links/DesktopLinks";
import { useLinks } from "../common/links/linksStore";
import { CommandPalette } from "./palette/CommandPalette";
import { usePaletteCommands } from "./palette/usePaletteCommands";
import { usePaletteShortcut } from "./palette/usePaletteShortcut";
import { MissionControl } from "./mission/MissionControl";
import { useMissionControl } from "./mission/useMissionControl";
import { SnapBar } from "./SnapBar";
import { SnapPreview } from "./SnapPreview";
import { StatusPill } from "./StatusPill";
import { useDesktopShortcuts } from "./useDesktopShortcuts";
import { useWindowManager } from "./useWindowManager";
import { useWorkspaceBounds } from "./useWorkspaceBounds";
import { Widgets } from "./widgets/Widgets";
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
  const [palette, setPalette] = useState(false);
  const mission = useMissionControl();
  const { links } = useLinks();
  useDesktopShortcuts(wm);
  usePaletteShortcut(useCallback(() => setPalette((v) => !v), []));

  // Tiles only for windows on screen, in opening order so they keep their places.
  const windows = wm.state.windows;
  const tiles = useMemo(
    () => (mission.active && bounds ? overviewLayout(windows.filter((w) => !w.minimized), bounds) : []),
    [mission.active, bounds, windows],
  );

  const open = (id: string) => {
    setLauncher(false);
    wm.open(id);
  };

  useOpenAppRequests(wm.open);
  const commands = usePaletteCommands({ openApp: wm.open, showMissionControl: mission.show, signOut: onSignOut });

  return (
    <div className={styles.desktop}>
      <Wallpaper />
      <StatusPill hostname={settings?.name ?? summary?.hostname ?? ""} online={summary !== null} />
      <Isolate name="links">
        <DesktopLinks />
      </Isolate>
      <Isolate name="icons">
        <DesktopIcons bounds={bounds} linkCount={links.length} />
      </Isolate>
      <Isolate name="widgets">
        <Widgets summary={summary} />
      </Isolate>
      <div ref={workspace} className={styles.workspace} aria-label={t("shell.desktop")}>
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
                onPick={() => {
                  wm.focus(win.id);
                  mission.hide();
                }}
              />
            ) : null;
          })}
      </div>
      <Isolate name="dock">
        <Dock
          wm={wm}
          launcherOpen={launcher}
          onLauncher={() => setLauncher((v) => !v)}
          missionOpen={mission.active}
          onMission={mission.toggle}
        />
      </Isolate>
      <Isolate name="clock">
        <ClockPill username={user.username} onAbout={() => open("about")} onSettings={() => open("settings")} onSignOut={onSignOut} />
      </Isolate>
      {launcher && <Launcher onOpen={open} onClose={() => setLauncher(false)} />}
      <CommandPalette open={palette} onOpenChange={setPalette} commands={commands} />
    </div>
  );
}
