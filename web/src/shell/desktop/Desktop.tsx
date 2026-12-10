import { useCallback, useMemo, useRef, useState } from "react";
import { findApp } from "@/apps/registry";
import { openSettingsPage } from "@/apps/settings/navigation";
import { setAppearance } from "@/design/theme/appearance";
import { t } from "@/i18n";
import { Wallpaper } from "../common/Wallpaper";
import { useSummary } from "../common/useSummary";
import type { ShellProps } from "../Shell";
import type { SnapZone } from "../wm/snap";
import { ClockPill } from "./ClockPill";
import { Dock } from "./dock/Dock";
import { Launcher } from "./launcher/Launcher";
import { buildCommands } from "./palette/commands";
import { CommandPalette } from "./palette/CommandPalette";
import { usePaletteShortcut } from "./palette/usePaletteShortcut";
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
  const [preview, setPreview] = useState<SnapZone | null>(null);
  const [launcher, setLauncher] = useState(false);
  const [palette, setPalette] = useState(false);
  useDesktopShortcuts(wm);
  usePaletteShortcut(useCallback(() => setPalette((v) => !v), []));

  const open = (id: string) => {
    setLauncher(false);
    wm.open(id);
  };

  const openApp = wm.open;
  const commands = useMemo(
    () =>
      buildCommands({
        openApp,
        openSettings: (pageId) => {
          openSettingsPage(pageId);
          openApp("settings");
        },
        setTheme: (theme) => setAppearance({ theme }),
        signOut: onSignOut,
      }),
    [openApp, onSignOut],
  );

  return (
    <div className={styles.desktop}>
      <Wallpaper />
      <StatusPill hostname={summary?.hostname ?? ""} online={summary !== null} />
      <Widgets summary={summary} />
      <div ref={workspace} className={styles.workspace} aria-label={t("shell.desktop")}>
        {bounds && <SnapPreview zone={preview} bounds={bounds} />}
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
              />
            ) : null;
          })}
      </div>
      <Dock wm={wm} launcherOpen={launcher} onLauncher={() => setLauncher((v) => !v)} />
      <ClockPill username={user.username} onAbout={() => open("about")} onSettings={() => open("settings")} onSignOut={onSignOut} />
      {launcher && <Launcher onOpen={open} onClose={() => setLauncher(false)} />}
      <CommandPalette open={palette} onOpenChange={setPalette} commands={commands} />
    </div>
  );
}
