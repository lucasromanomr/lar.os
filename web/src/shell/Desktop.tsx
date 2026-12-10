import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { t } from "../i18n";
import { APPS, AppIcon, findApp } from "./apps";
import { Clock } from "./Clock";
import { Logo } from "./Logo";
import type { ShellProps } from "./Shell";
import { UserMenu } from "./UserMenu";
import { Window } from "./Window";
import {
  type Bounds,
  type Rect,
  type SavedGeometry,
  type WmState,
  clampAll,
  closeWindow,
  emptyWm,
  focusWindow,
  minimizeWindow,
  openWindow,
  setWindowRect,
  toggleMaximize,
  topWindow,
} from "./windows";

const STORAGE_KEY = "lar.windows.v1";
/** Space kept free at the bottom of the workspace for the dock. */
const DOCK_RESERVE = 92;

function loadGeometry(): Record<string, SavedGeometry> {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Record<string, SavedGeometry>;
  } catch {
    return {};
  }
}

function saveGeometry(state: WmState): void {
  const all = loadGeometry();
  for (const { id, x, y, w, h, maximized } of state.windows) all[id] = { x, y, w, h, maximized };
  localStorage.setItem(STORAGE_KEY, JSON.stringify(all));
}

export function Desktop({ user, hostname, onSignOut }: ShellProps) {
  const [wm, setWm] = useState<WmState>(emptyWm);
  const [bounds, setBounds] = useState<Bounds | null>(null);
  const [focusRequest, setFocusRequest] = useState({ id: "", n: 0 });
  const workspace = useRef<HTMLDivElement>(null);
  const wmRef = useRef(wm);
  wmRef.current = wm;

  useLayoutEffect(() => {
    const el = workspace.current;
    if (!el) return;
    const measure = () => {
      const next = { width: el.clientWidth, height: Math.max(0, el.clientHeight - DOCK_RESERVE) };
      setBounds(next);
      setWm((s) => clampAll(s, next));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const requestFocus = (id: string | undefined) => {
    if (id) setFocusRequest((r) => ({ id, n: r.n + 1 }));
  };

  const open = useCallback(
    (id: string) => {
      if (!bounds) return;
      setWm((s) => openWindow(s, id, bounds, loadGeometry()[id]));
      requestFocus(id);
    },
    [bounds],
  );

  /** Dock click: open, bring forward, or minimise the window already in front. */
  const activate = (id: string) => {
    const win = wm.windows.find((w) => w.id === id);
    if (win && !win.minimized && topWindow(wm)?.id === id) setWm((s) => minimizeWindow(s, id));
    else open(id);
  };

  const close = (id: string) => {
    const next = closeWindow(wm, id);
    setWm(next);
    requestFocus(topWindow(next)?.id);
  };

  const commit = () => saveGeometry(wmRef.current);

  const focusedId = topWindow(wm)?.id;

  return (
    <div className="desktop wallpaper">
      <header className="topbar glass">
        <div className="topbar-start">
          <Logo className="topbar-logo" />
          <span className="topbar-host">{hostname || t("app.name")}</span>
        </div>
        <div className="topbar-end">
          <Clock />
          <UserMenu username={user.username} onAbout={() => open("about")} onSignOut={onSignOut} />
        </div>
      </header>

      <div className="workspace" ref={workspace}>
        {bounds &&
          wm.windows.map((win) => {
            const app = findApp(win.id);
            if (!app) return null;
            return (
              <Window
                key={win.id}
                win={win}
                app={app}
                bounds={bounds}
                focused={win.id === focusedId}
                focusToken={focusRequest.id === win.id ? focusRequest.n : 0}
                onFocus={() => setWm((s) => focusWindow(s, win.id))}
                onRect={(rect: Rect) => setWm((s) => setWindowRect(s, win.id, rect, bounds))}
                onCommit={commit}
                onMinimize={() => {
                  const next = minimizeWindow(wm, win.id);
                  setWm(next);
                  requestFocus(topWindow(next)?.id);
                }}
                onToggleMaximize={() => {
                  const next = toggleMaximize(wm, win.id);
                  setWm(next);
                  saveGeometry(next);
                }}
                onClose={() => close(win.id)}
              >
                <app.Component />
              </Window>
            );
          })}
      </div>

      <nav className="dock glass" aria-label={t("shell.dock")}>
        {APPS.map((app) => {
          const win = wm.windows.find((w) => w.id === app.id);
          return (
            <button
              key={app.id}
              type="button"
              className={`dock-item${win ? " is-open" : ""}`}
              aria-label={t(app.titleKey)}
              aria-pressed={win !== undefined && !win.minimized}
              onClick={() => activate(app.id)}
            >
              <AppIcon app={app} size="lg" />
              <span className="dock-tip" aria-hidden="true">
                {t(app.titleKey)}
              </span>
            </button>
          );
        })}
      </nav>
    </div>
  );
}
