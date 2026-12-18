import { LayoutGrid, PanelsTopLeft, SquarePlus } from "@/design/icons";
import { useEffect, useRef, useState } from "react";
import { ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { MiniPlayer } from "../../common/player";
import type { WindowManager } from "../useWindowManager";
import { useReorder } from "../../handheld/home/useReorder";
import { moveKept, updateDock, useKept } from "./dockStore";
import { AddToDock } from "./AddToDock";
import { DockItem } from "./DockItem";
import { useDockEntries } from "./useDockEntries";
import styles from "./Dock.module.css";

/** The kept apps first (the pinned ones until the Dock is edited), then any other open app, in the order it was opened. */
export function dockIds(openIds: readonly string[], kept: readonly string[]): string[] {
  return [...kept, ...openIds.filter((id) => !kept.includes(id))];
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
  const launcher = useDockFocus(wm, kept);
  const entries = useDockEntries(dockIds(open.map((w) => w.id), kept));
  // Only kept apps reorder (an app that is only running stays after them), by the ids on show:
  // a kept installed app that is gone leaves a gap in `kept` but not in the Dock.
  const shown = entries.filter((entry) => kept.includes(entry.id)).map((entry) => entry.id);
  const sort = useReorder((from, to) =>
    updateDock(kept, (list) => moveKept(list, list.indexOf(shown[from] ?? ""), list.indexOf(shown[Math.min(to, shown.length - 1)] ?? ""))),
  );
  const [adding, setAdding] = useState(false);
  return (
    <>
    <ContextMenuArea items={[{ label: t("dock.addApps"), icon: <SquarePlus />, onSelect: () => setAdding(true) }]}>
    <nav className={`${styles.dock} material sq`} aria-label={t("shell.dock")} data-dock="">
      <button
        ref={launcher}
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
        {entries.map((entry, index) => {
          const { id } = entry;
          const win = open.find((w) => w.id === id);
          const active = wm.top?.id === id;
          const activate = () => {
            if (entry.open) entry.open();
            else if (!win) wm.open(id);
            else if (active) wm.minimize(id);
            else wm.focus(id);
          };
          return (
            <DockItem
              key={id}
              entry={entry}
              running={Boolean(win)}
              active={active}
              minimized={win?.minimized || wm.leaving.get(id) === "minimize"}
              onActivate={() => !sort.dragged() && activate()}
              onShow={() => wm.open(id)}
              onClose={() => wm.close(id)}
              kept={{ on: kept.includes(id), toggle: () => toggle(id) }}
              lifted={sort.dragging === index}
              onPointerDown={index < shown.length ? sort.begin(index) : undefined}
            />
          );
        })}
      </ul>
      <MiniPlayer />
    </nav>
    </ContextMenuArea>
    {adding && <AddToDock onClose={() => setAdding(false)} />}
    </>
  );
}

/** When the last window exits, give keyboard users a route back without stealing focus from menus. */
function useDockFocus({ top, leaving }: WindowManager, kept: readonly string[]) {
  const launcher = useRef<HTMLButtonElement>(null);
  const previous = useRef(top?.id);
  useEffect(() => {
    const id = previous.current;
    previous.current = top?.id;
    if (top || !id || !leaving.has(id)) return;
    const active = document.activeElement;
    if (active && active !== document.body && !active.closest("[inert]")) return;
    const stays = kept.includes(id) || leaving.get(id) === "minimize";
    const dock = launcher.current?.closest("nav");
    const icon = stays ? dock?.querySelector<HTMLButtonElement>(`[data-dock-app="${CSS.escape(id)}"]`) : null;
    (icon ?? launcher.current)?.focus();
  }, [top, leaving, kept]);
  return launcher;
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
