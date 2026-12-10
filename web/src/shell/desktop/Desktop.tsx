import { useRef, useState } from "react";
import { findApp } from "@/apps/registry";
import { t } from "@/i18n";
import { Wallpaper } from "../common/Wallpaper";
import { useServerSettings } from "../common/useServerSettings";
import { useSummary } from "../common/useSummary";
import type { ShellProps } from "../Shell";
import type { SnapZone } from "../wm/snap";
import { ClockPill } from "./ClockPill";
import { Dock } from "./dock/Dock";
import { Launcher } from "./launcher/Launcher";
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
  const [preview, setPreview] = useState<SnapZone | null>(null);
  const [launcher, setLauncher] = useState(false);
  useDesktopShortcuts(wm);

  const open = (id: string) => {
    setLauncher(false);
    wm.open(id);
  };

  return (
    <div className={styles.desktop}>
      <Wallpaper />
      <StatusPill hostname={settings?.name ?? summary?.hostname ?? ""} online={summary !== null} />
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
    </div>
  );
}
