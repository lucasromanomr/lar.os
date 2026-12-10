import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { t } from "../i18n";
import { APPS, findApp } from "./apps";
import type { WindowApi } from "./context";
import { Dock } from "./Dock";
import { type Bounds, type Rect, type SnapZone, missionLayout, snapRect } from "./geometry";
import { MenuBar } from "./MenuBar";
import type { ShellProps } from "./Shell";
import { Window } from "./Window";
import {
  type WmState,
  clampAll,
  closeWindow,
  emptyWm,
  focusWindow,
  minimizeWindow,
  openWindow,
  parseSaved,
  setWindowRect,
  shownRect,
  snapWindow,
  toggleZoom,
  topWindow,
} from "./windows";

const STORAGE_KEY = "lar.windows.v2";
const MENUBAR_H = 28;
/** Space kept for the Dock at the bottom of the workspace; snapping stops above it. */
const DOCK_RESERVE = 78;

type Saved = Record<string, unknown>;

function loadSaved(): Saved {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as unknown;
    return raw && typeof raw === "object" ? (raw as Saved) : {};
  } catch {
    return {};
  }
}

function save(state: WmState): void {
  const all = loadSaved();
  for (const { id, x, y, w, h, snap } of state.windows) all[id] = { x, y, w, h, snap };
  localStorage.setItem(STORAGE_KEY, JSON.stringify(all));
}

const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function measure(): Bounds {
  return { width: window.innerWidth, height: Math.max(0, window.innerHeight - MENUBAR_H) };
}

/** Animates a window toward (or, reversed, out of) its Dock icon. */
function genie(id: string, reverse: boolean): Promise<void> {
  const el = document.querySelector<HTMLElement>(`[data-window="${id}"]`);
  const target = document.querySelector<HTMLElement>(`[data-dock-app="${id}"]`);
  if (!el || !target || reducedMotion()) return Promise.resolve();
  const from = el.getBoundingClientRect();
  const to = target.getBoundingClientRect();
  const base = el.style.transform;
  const dx = to.left + to.width / 2 - (from.left + from.width / 2);
  const dy = to.top + to.height / 2 - (from.top + from.height / 2);
  const scale = Math.max(0.04, to.width / from.width);
  const frames: Keyframe[] = [
    { transform: base, opacity: 1, offset: 0 },
    { transform: `${base} translate(${dx * 0.45}px, ${dy * 0.55}px) scale(${0.55}, ${0.4})`, opacity: 0.9, offset: 0.5 },
    { transform: `${base} translate(${dx}px, ${dy}px) scale(${scale})`, opacity: 0, offset: 1 },
  ];
  const ordered = reverse ? frames.map((f) => ({ ...f, offset: 1 - (f.offset ?? 0) })).reverse() : frames;
  const animation = el.animate(ordered, {
    duration: reverse ? 380 : 420,
    easing: reverse ? "cubic-bezier(0.2, 0.9, 0.3, 1)" : "cubic-bezier(0.5, 0, 0.75, 0.4)",
  });
  return animation.finished.then(
    () => undefined,
    () => undefined,
  );
}

export function Desktop({ user, hostname, onSignOut }: ShellProps) {
  const [wm, setWm] = useState<WmState>(emptyWm);
  const [screen, setScreen] = useState<Bounds>(measure);
  const [preview, setPreview] = useState<SnapZone | null>(null);
  const [mission, setMission] = useState(false);
  const [titles, setTitles] = useState<Record<string, string | null>>({});
  const [args, setArgs] = useState<Record<string, WindowApi["arg"]>>({});
  const [focusRequest, setFocusRequest] = useState({ id: "", n: 0 });
  const [launching, setLaunching] = useState<string | null>(null);
  const wmRef = useRef(wm);
  wmRef.current = wm;

  const area: Bounds = { width: screen.width, height: Math.max(0, screen.height - DOCK_RESERVE) };
  const areaRef = useRef(area);
  areaRef.current = area;

  useLayoutEffect(() => {
    const onResize = () => {
      const next = measure();
      setScreen(next);
      setWm((s) => clampAll(s, { width: next.width, height: Math.max(0, next.height - DOCK_RESERVE) }));
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const requestFocus = (id: string | undefined) => {
    if (id) setFocusRequest((r) => ({ id, n: r.n + 1 }));
  };

  const open = useCallback((id: string, arg?: string) => {
    const app = findApp(id);
    if (!app) return;
    const current = wmRef.current;
    const existing = current.windows.find((w) => w.id === id);
    const next = openWindow(current, id, areaRef.current, {
      saved: parseSaved(loadSaved()[id]),
      size: app.size,
      min: app.min,
    });
    setWm(next);
    if (arg !== undefined) setArgs((a) => ({ ...a, [id]: { value: arg, n: (a[id]?.n ?? 0) + 1 } }));
    if (!existing) {
      setLaunching(id);
      setTimeout(() => setLaunching((l) => (l === id ? null : l)), 700);
    } else if (existing.minimized) {
      requestAnimationFrame(() => void genie(id, true));
    }
    setMission(false);
    requestFocus(id);
  }, []);

  const minimize = useCallback((id: string) => {
    void genie(id, false).then(() => {
      const next = minimizeWindow(wmRef.current, id);
      setWm(next);
      requestFocus(topWindow(next)?.id);
    });
  }, []);

  const close = useCallback((id: string) => {
    const el = document.querySelector<HTMLElement>(`[data-window="${id}"] .window-frame`);
    const done = () => {
      const current = wmRef.current;
      save(current);
      const next = closeWindow(current, id);
      setWm(next);
      requestFocus(topWindow(next)?.id);
    };
    if (el && !reducedMotion()) {
      el.animate([{ opacity: 1, transform: "scale(1)" }, { opacity: 0, transform: "scale(0.97)" }], {
        duration: 140,
        easing: "ease-in",
      }).finished.then(done, done);
    } else {
      done();
    }
  }, []);

  const snap = useCallback((id: string, zone: SnapZone | null) => {
    const next = snapWindow(wmRef.current, id, zone);
    setWm(next);
    save(next);
  }, []);

  const zoom = useCallback((id: string) => {
    const next = toggleZoom(wmRef.current, id);
    setWm(next);
    save(next);
  }, []);

  /** Dock click: open, bring forward, or minimise the window already in front. */
  const activate = (id: string) => {
    const win = wm.windows.find((w) => w.id === id);
    if (win && !win.minimized && topWindow(wm)?.id === id && !mission) minimize(id);
    else open(id);
  };

  const focused = mission ? undefined : topWindow(wm);

  // Keyboard: Ctrl+Option+arrows snap the front window, Ctrl+↑ toggles Mission Control.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && mission) {
        setMission(false);
        return;
      }
      if (!e.ctrlKey || e.metaKey || e.shiftKey) return;
      if (!e.altKey && e.key === "ArrowUp") {
        e.preventDefault();
        setMission((m) => !m);
        return;
      }
      const top = topWindow(wmRef.current);
      if (!e.altKey || !top || !findApp(top.id)?.resizable) return;
      const zone: Record<string, SnapZone | null> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "fill", ArrowDown: null };
      if (e.key in zone) {
        e.preventDefault();
        snap(top.id, zone[e.key] ?? null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mission, snap]);

  const windowCommand = (command: string) => {
    if (command === "mission") return setMission((m) => !m);
    if (!focused) return;
    const map: Record<string, () => void> = {
      "window.minimize": () => minimize(focused.id),
      "window.zoom": () => zoom(focused.id),
      "window.close": () => close(focused.id),
      "window.left": () => snap(focused.id, "left"),
      "window.right": () => snap(focused.id, "right"),
      "window.fill": () => snap(focused.id, "fill"),
      "window.restore": () => snap(focused.id, null),
    };
    map[command]?.();
  };

  const visible = wm.windows.filter((w) => !w.minimized);
  const tiles = mission ? missionLayout(visible.map((w) => shownRect(w, area)), area) : [];
  const tileOf = (id: string) => {
    const i = visible.findIndex((w) => w.id === id);
    return mission && i >= 0 ? (tiles[i] ?? null) : null;
  };
  const previewRect: Rect | null = preview ? snapRect(preview, area) : null;

  return (
    <div className="desktop wallpaper">
      <MenuBar
        hostname={hostname}
        username={user.username}
        focusedApp={focused ? findApp(focused.id) : undefined}
        focusedWindow={focused}
        onOpen={open}
        onWindowCommand={windowCommand}
        onSignOut={onSignOut}
      />

      <div className={`workspace${mission ? " is-mission" : ""}`} style={{ top: MENUBAR_H }}>
        {mission && <div className="mission-backdrop" onPointerDown={() => setMission(false)} />}

        {previewRect && (
          <div
            className="snap-preview sq"
            style={{
              transform: `translate(${previewRect.x}px, ${previewRect.y}px)`,
              width: previewRect.w,
              height: previewRect.h,
              // Above every other window, just under the one being dragged (it is on top).
              zIndex: wm.nextZ - 1,
            }}
            aria-hidden="true"
          />
        )}

        {wm.windows.map((win) => {
          const app = findApp(win.id);
          if (!app) return null;
          return (
            <Window
              key={win.id}
              win={win}
              app={app}
              rect={shownRect(win, area)}
              screen={screen}
              top={MENUBAR_H}
              focused={win.id === focused?.id}
              tile={tileOf(win.id)}
              focusToken={focusRequest.id === win.id ? focusRequest.n : 0}
              arg={args[win.id] ?? null}
              onFocus={() => setWm((s) => focusWindow(s, win.id))}
              onMove={(rect) => setWm((s) => setWindowRect(s, win.id, rect, areaRef.current, app.min))}
              onPreview={setPreview}
              onSnap={(zone) => snap(win.id, zone)}
              onCommit={() => save(wmRef.current)}
              onMinimize={() => minimize(win.id)}
              onZoom={() => zoom(win.id)}
              onClose={() => close(win.id)}
              onTitle={(title) => setTitles((all) => (all[win.id] === title ? all : { ...all, [win.id]: title }))}
              openApp={open}
              signOut={onSignOut}
              onMissionPick={() => {
                setMission(false);
                setWm((s) => focusWindow(s, win.id));
                requestFocus(win.id);
              }}
            />
          );
        })}

        {mission &&
          visible.map((win, i) => {
            const tile = tiles[i];
            const app = findApp(win.id);
            if (!tile || !app) return null;
            const r = shownRect(win, area);
            return (
              <div
                key={win.id}
                className="mission-label"
                style={{ left: tile.x + (r.w * tile.scale) / 2, top: tile.y + r.h * tile.scale + 10 }}
              >
                {titles[win.id] ?? t(app.titleKey)}
              </div>
            );
          })}
      </div>

      <Dock
        apps={APPS}
        windows={wm.windows}
        focusedId={focused?.id}
        launching={launching}
        onActivate={activate}
        onOpen={open}
        onQuit={close}
        onRestore={(id) => open(id)}
      />
    </div>
  );
}
