import { ChevronLeft } from "lucide-react";
import { type PointerEvent, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { subscribeMetrics } from "../api/client";
import type { SystemMetrics } from "../api/contracts";
import { locale, t } from "../i18n";
import { formatPercent, usagePercent } from "../lib/format";
import { useSettings } from "../settings/store";
import { APPS, type AppDef, AppIcon, findApp } from "./apps";
import { type WindowApi, WindowContext } from "./context";
import type { ShellProps } from "./Shell";

const today = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long" });
const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

type Opened = { app: AppDef; from: DOMRect | null; arg: WindowApi["arg"] };

/** A ring gauge for the home-screen widget. */
function Ring({ value, label, tone }: { value: number; label: string; tone: string }) {
  const r = 22;
  const c = 2 * Math.PI * r;
  return (
    <div className="ring" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(value)}>
      <svg viewBox="0 0 56 56" aria-hidden="true">
        <circle cx="28" cy="28" r={r} className="ring-track" />
        <circle
          cx="28"
          cy="28"
          r={r}
          className={`ring-value ${tone}`}
          strokeDasharray={c}
          strokeDashoffset={c * (1 - value / 100)}
          transform="rotate(-90 28 28)"
        />
      </svg>
      <span className="ring-text num">{formatPercent(value, locale)}</span>
      <span className="ring-label">{label}</span>
    </div>
  );
}

function ServerWidget({ hostname }: { hostname: string }) {
  const [metrics, setMetrics] = useState<SystemMetrics | null>(null);
  useEffect(() => subscribeMetrics(setMetrics), []);
  const disk = metrics?.disks[0];
  return (
    <section className="widget sq" aria-label={hostname || t("app.name")}>
      <div className="widget-head">
        <p className="widget-date">{today.format(new Date())}</p>
        <h1 className="widget-host">{hostname || t("app.name")}</h1>
      </div>
      <div className="widget-rings">
        <Ring value={metrics?.cpu.totalPercent ?? 0} label={t("monitor.cpu")} tone="tone-cpu" />
        <Ring
          value={metrics ? usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes) : 0}
          label={t("monitor.ram")}
          tone="tone-mem"
        />
        <Ring value={disk ? usagePercent(disk.usedBytes, disk.totalBytes) : 0} label={t("monitor.disk")} tone="tone-disk" />
      </div>
    </section>
  );
}

type PageProps = { opened: Opened; onClose: () => void; openApp: (id: string, arg?: string) => void; signOut: () => void };

function Page({ opened, onClose, openApp, signOut }: PageProps) {
  const { app } = opened;
  const ref = useRef<HTMLElement>(null);
  const [title, setTitle] = useState<string | null>(null);
  const [back, setBack] = useState<{ label: string; run: () => void } | null>(null);
  const [scrolled, setScrolled] = useState(false);
  const [drag, setDrag] = useState<number | null>(null);
  const closing = useRef(false);

  // Zoom out of the tapped icon, like opening an app on iOS.
  useEffect(() => {
    const el = ref.current;
    if (!el || reducedMotion()) return;
    const from = opened.from;
    const frames: Keyframe[] = from
      ? [
          {
            transform: `translate(${from.left + from.width / 2 - innerWidth / 2}px, ${from.top + from.height / 2 - innerHeight / 2}px) scale(${from.width / innerWidth}, ${from.height / innerHeight})`,
            opacity: 0.4,
            borderRadius: "40%",
          },
          { transform: "none", opacity: 1, borderRadius: "0px" },
        ]
      : [{ transform: "translateX(100%)" }, { transform: "none" }];
    el.animate(frames, { duration: 460, easing: "cubic-bezier(0.2, 0.9, 0.25, 1)" });
  }, [opened]);

  const dismiss = (fromX = 0) => {
    if (closing.current) return;
    closing.current = true;
    const el = ref.current;
    if (!el || reducedMotion()) return onClose();
    el.animate([{ transform: `translateX(${fromX}px)` }, { transform: "translateX(100%)" }], {
      duration: 300,
      easing: "cubic-bezier(0.3, 0.7, 0.3, 1)",
      fill: "forwards",
    }).finished.then(onClose, onClose);
  };

  const goBack = () => (back ? back.run() : dismiss());

  // Swipe from the left edge: the page follows the finger; far or fast enough goes back.
  const onEdgeDown = (event: PointerEvent<HTMLDivElement>) => {
    const startX = event.clientX;
    const startT = performance.now();
    event.currentTarget.setPointerCapture(event.pointerId);
    const target = event.currentTarget;
    const move = (e: globalThis.PointerEvent) => setDrag(Math.max(0, e.clientX - startX));
    const up = (e: globalThis.PointerEvent) => {
      target.removeEventListener("pointermove", move);
      target.removeEventListener("pointerup", up);
      target.removeEventListener("pointercancel", up);
      const dx = Math.max(0, e.clientX - startX);
      const fast = dx / Math.max(1, performance.now() - startT) > 0.6;
      setDrag(null);
      if (dx > innerWidth * 0.33 || (fast && dx > 40)) {
        if (back) back.run();
        else dismiss(dx);
      }
    };
    target.addEventListener("pointermove", move);
    target.addEventListener("pointerup", up);
    target.addEventListener("pointercancel", up);
  };

  const api = useMemo<WindowApi>(
    () => ({
      mode: "handheld",
      focused: true,
      beginDrag: () => {},
      toggleZoom: () => {},
      setTitle,
      setBack,
      openApp,
      signOut,
      arg: opened.arg,
    }),
    [openApp, signOut, opened.arg],
  );

  const shownTitle = title ?? t(app.titleKey);

  return (
    <section
      ref={ref}
      className="page"
      role="dialog"
      aria-modal="true"
      aria-label={shownTitle}
      style={drag !== null ? { transform: `translateX(${drag}px)`, transition: "none" } : undefined}
      onKeyDown={(e) => e.key === "Escape" && goBack()}
    >
      <header className={`navbar${scrolled ? " is-scrolled" : ""}`}>
        <button type="button" className="nav-back" onClick={goBack} autoFocus>
          <ChevronLeft aria-hidden="true" />
          <span>{back?.label ?? t("shell.home")}</span>
        </button>
        <h2 className="nav-title" aria-hidden={!scrolled}>
          {shownTitle}
        </h2>
      </header>
      <div className="page-scroll" onScroll={(e) => setScrolled(e.currentTarget.scrollTop > 38)}>
        <h1 className="large-title">{shownTitle}</h1>
        <WindowContext.Provider value={api}>
          <Suspense fallback={<div className="window-loading" />}>
            <app.Component />
          </Suspense>
        </WindowContext.Provider>
      </div>
      <div className="edge-swipe" onPointerDown={onEdgeDown} aria-hidden="true" />
    </section>
  );
}

export function Handheld({ hostname, onSignOut }: ShellProps) {
  const [opened, setOpened] = useState<Opened | null>(null);
  const { dockApps } = useSettings();
  const lastIcon = useRef<HTMLElement | null>(null);
  const argN = useRef(0);

  const open = (id: string, from: HTMLElement | null, arg?: string) => {
    const app = findApp(id);
    if (!app) return;
    lastIcon.current = from;
    setOpened({
      app,
      from: from?.querySelector(".app-icon")?.getBoundingClientRect() ?? null,
      arg: arg === undefined ? null : { value: arg, n: ++argN.current },
    });
  };

  const close = () => {
    setOpened(null);
    lastIcon.current?.focus();
  };

  const launcher = (apps: AppDef[], withLabels: boolean) =>
    apps.map((a) => (
      <li key={a.id}>
        <button type="button" className="launcher-item" onClick={(e) => open(a.id, e.currentTarget)}>
          <AppIcon app={a} className="launcher-icon" />
          {withLabels ? <span className="launcher-label">{t(a.titleKey)}</span> : <span className="sr-only">{t(a.titleKey)}</span>}
        </button>
      </li>
    ));

  const docked = dockApps
    .map(findApp)
    .filter((a): a is AppDef => a !== undefined)
    .slice(0, 4);

  return (
    <div className="handheld wallpaper">
      <div className="home" inert={opened !== null}>
        <ServerWidget hostname={hostname} />
        <ul className="home-grid" aria-label={t("shell.apps")}>
          {launcher(APPS.filter((a) => a.launcher), true)}
        </ul>
        <nav className="home-dock sq" aria-label={t("shell.dock")}>
          <ul>{launcher(docked, false)}</ul>
        </nav>
      </div>
      {opened && <Page key={opened.app.id} opened={opened} onClose={close} openApp={(id, arg) => open(id, null, arg)} signOut={onSignOut} />}
    </div>
  );
}
