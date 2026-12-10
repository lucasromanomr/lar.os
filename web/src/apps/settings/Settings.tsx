import { ChevronRight, Image, LogOut, type LucideIcon, Palette, PanelBottom, Search, UserRound } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { api } from "../../api/client";
import { type MessageKey, t } from "../../i18n";
import { ACCENTS, WALLPAPERS, settings, useSettings } from "../../settings/store";
import { APPS, AppIcon } from "../../shell/apps";
import { useWindow } from "../../shell/context";
import { Toolbar } from "../../shell/Toolbar";

type PaneId = "appearance" | "dock" | "wallpaper" | "account";
const PANES: { id: PaneId; key: MessageKey; Icon: LucideIcon; tone: string }[] = [
  { id: "appearance", key: "settings.appearance", Icon: Palette, tone: "tone-indigo" },
  { id: "dock", key: "settings.desktopDock", Icon: PanelBottom, tone: "tone-graphite" },
  { id: "wallpaper", key: "settings.wallpaper", Icon: Image, tone: "tone-cyan" },
  { id: "account", key: "settings.account", Icon: UserRound, tone: "tone-orange" },
];

function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="form-group">
      {title && <h3 className="form-group-title">{title}</h3>}
      <div className="form-group-body sq">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="form-row">
      <div className="form-row-label">
        <span>{label}</span>
        {hint && <small>{hint}</small>}
      </div>
      <div className="form-row-control">{children}</div>
    </div>
  );
}

function Switch({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return <button type="button" role="switch" className="switch" aria-checked={checked} aria-label={label} onClick={() => onChange(!checked)} />;
}

function AppearancePane() {
  const s = useSettings();
  return (
    <>
      <Group>
        <Row label={t("settings.appearance")}>
          <div className="theme-picker" role="radiogroup">
            {(["light", "dark", "auto"] as const).map((theme) => (
              <button
                key={theme}
                type="button"
                role="radio"
                aria-checked={s.theme === theme}
                className="theme-option"
                onClick={() => settings.update({ theme })}
              >
                <span className={`theme-preview sq theme-preview-${theme}`} aria-hidden="true">
                  <span className="theme-preview-window sq" />
                </span>
                <span>{t(`settings.theme.${theme}` as MessageKey)}</span>
              </button>
            ))}
          </div>
        </Row>
      </Group>
      <Group>
        <Row label={t("settings.accent")}>
          <div className="accent-row" role="radiogroup">
            {ACCENTS.map((accent) => (
              <button
                key={accent}
                type="button"
                role="radio"
                aria-checked={s.accent === accent}
                aria-label={t(`settings.accent.${accent}` as MessageKey)}
                title={t(`settings.accent.${accent}` as MessageKey)}
                className={`accent-dot accent-${accent}`}
                onClick={() => settings.update({ accent })}
              />
            ))}
          </div>
        </Row>
        <Row label={t("settings.reduceTransparency")} hint={t("settings.reduceTransparencyHint")}>
          <Switch
            checked={s.reduceTransparency}
            label={t("settings.reduceTransparency")}
            onChange={(v) => settings.update({ reduceTransparency: v })}
          />
        </Row>
      </Group>
    </>
  );
}

function DockPane() {
  const s = useSettings();
  return (
    <>
      <Group>
        <Row label={t("settings.dockMagnification")} hint={t("settings.dockMagnificationHint")}>
          <Switch
            checked={s.dockMagnification}
            label={t("settings.dockMagnification")}
            onChange={(v) => settings.update({ dockMagnification: v })}
          />
        </Row>
      </Group>
      <Group title={t("settings.dockApps")}>
        {APPS.map((app) => (
          <Row key={app.id} label={t(app.titleKey)}>
            <AppIcon app={app} className="settings-app-icon" />
            <Switch
              checked={s.dockApps.includes(app.id)}
              label={t("dock.keep")}
              onChange={(keep) =>
                settings.update({ dockApps: keep ? [...s.dockApps, app.id] : s.dockApps.filter((id) => id !== app.id) })
              }
            />
          </Row>
        ))}
      </Group>
    </>
  );
}

function WallpaperPane() {
  const s = useSettings();
  return (
    <Group>
      <div className="wallpaper-grid" role="radiogroup">
        {WALLPAPERS.map((w) => (
          <button key={w} type="button" role="radio" aria-checked={s.wallpaper === w} className="wallpaper-option" onClick={() => settings.update({ wallpaper: w })}>
            <span className={`wallpaper-thumb sq wallpaper-${w}`} aria-hidden="true" />
            <span>{t(`settings.wallpaper.${w}` as MessageKey)}</span>
          </button>
        ))}
      </div>
    </Group>
  );
}

function AccountPane() {
  const win = useWindow();
  const [name, setName] = useState<string | null>(null);
  useEffect(() => {
    api.authStatus().then((s) => setName(s.user?.username ?? null), () => {});
  }, []);
  return (
    <Group>
      <Row label={name ?? "…"} hint={t("settings.accountHint")}>
        <button type="button" className="btn sq" onClick={win.signOut}>
          <LogOut aria-hidden="true" className="btn-icon" />
          {t("shell.signOut")}
        </button>
      </Row>
    </Group>
  );
}

const CONTENT: Record<PaneId, () => ReactNode> = {
  appearance: () => <AppearancePane />,
  dock: () => <DockPane />,
  wallpaper: () => <WallpaperPane />,
  account: () => <AccountPane />,
};

function PaneIcon({ Icon, tone }: { Icon: LucideIcon; tone: string }) {
  return (
    <span className={`pane-icon sq ${tone}`} aria-hidden="true">
      <Icon />
    </span>
  );
}

export function Settings() {
  const win = useWindow();
  const compact = win.mode === "handheld";
  const [pane, setPane] = useState<PaneId | null>(compact ? null : "appearance");
  const [query, setQuery] = useState("");
  const { setTitle, setBack } = win;
  const current = PANES.find((p) => p.id === pane);

  useEffect(() => {
    if (!compact) return;
    setTitle(current ? t(current.key) : null);
    setBack(current ? { label: t("apps.settings"), run: () => setPane(null) } : null);
  }, [compact, current, setTitle, setBack]);

  const panes = PANES.filter((p) => t(p.key).toLowerCase().includes(query.trim().toLowerCase()));

  if (compact) {
    if (current) return <div className="settings is-compact">{CONTENT[current.id]()}</div>;
    return (
      <div className="settings is-compact">
        <div className="form-group-body sq settings-list">
          {PANES.map((p) => (
            <button key={p.id} type="button" className="settings-list-row" onClick={() => setPane(p.id)}>
              <PaneIcon Icon={p.Icon} tone={p.tone} />
              <span>{t(p.key)}</span>
              <ChevronRight aria-hidden="true" className="chevron" />
            </button>
          ))}
        </div>
      </div>
    );
  }

  return (
    <div className="settings">
      <aside className="sidebar" onPointerDown={(e) => !(e.target as HTMLElement).closest("button, input") && win.beginDrag(e)}>
        <div className="sidebar-top" onDoubleClick={win.toggleZoom} />
        <label className="search sq sidebar-search">
          <Search aria-hidden="true" />
          <input type="search" placeholder={t("settings.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <ul>
          {panes.map((p) => (
            <li key={p.id}>
              <button
                type="button"
                className={`sidebar-item sq${pane === p.id ? " is-active" : ""}`}
                aria-current={pane === p.id ? "page" : undefined}
                onClick={() => setPane(p.id)}
              >
                <PaneIcon Icon={p.Icon} tone={p.tone} />
                <span>{t(p.key)}</span>
              </button>
            </li>
          ))}
        </ul>
      </aside>
      <div className="settings-main">
        <Toolbar inset={false} title={current ? t(current.key) : ""} />
        <div className="settings-scroll">{current && CONTENT[current.id]()}</div>
      </div>
    </div>
  );
}
