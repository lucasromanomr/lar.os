import { ChevronLeft } from "lucide-react";
import { useRef, useState } from "react";
import { locale, t } from "../i18n";
import { APPS, type AppDef, AppIcon, findApp } from "./apps";
import type { ShellProps } from "./Shell";
import { UserMenu } from "./UserMenu";

const today = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long" });

export function Handheld({ user, hostname, onSignOut }: ShellProps) {
  const [openId, setOpenId] = useState<string | null>(null);
  const [closing, setClosing] = useState(false);
  const opener = useRef<HTMLElement | null>(null);
  const app = openId ? findApp(openId) : undefined;

  const open = (id: string, from: HTMLElement) => {
    opener.current = from;
    setClosing(false);
    setOpenId(id);
  };

  const finishClose = () => {
    setOpenId(null);
    setClosing(false);
    opener.current?.focus();
  };

  const close = () => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) finishClose();
    else setClosing(true);
  };

  const launcher = (apps: AppDef[]) =>
    apps.map((a) => (
      <li key={a.id}>
        <button type="button" className="launcher-item" onClick={(e) => open(a.id, e.currentTarget)}>
          <AppIcon app={a} size="lg" />
          <span className="launcher-label">{t(a.titleKey)}</span>
        </button>
      </li>
    ));

  return (
    <div className="handheld wallpaper">
      <div className="home" inert={app !== undefined}>
        <header className="home-header">
          <div>
            <p className="home-date">{today.format(new Date())}</p>
            <h1 className="home-host">{hostname || t("app.name")}</h1>
          </div>
          <UserMenu username={user.username} onAbout={() => setOpenId("about")} onSignOut={onSignOut} />
        </header>
        <ul className="home-grid" aria-label={t("shell.apps")}>
          {launcher(APPS)}
        </ul>
        <nav className="home-dock glass" aria-label={t("shell.dock")}>
          <ul>{launcher(APPS.filter((a) => a.pinned))}</ul>
        </nav>
      </div>

      {app && (
        <section
          className={`sheet${closing ? " is-closing" : ""}`}
          role="dialog"
          aria-modal="true"
          aria-label={t(app.titleKey)}
          onAnimationEnd={() => closing && finishClose()}
          onKeyDown={(e) => e.key === "Escape" && close()}
        >
          <header className="sheet-bar glass">
            <button type="button" className="sheet-back" onClick={close} autoFocus>
              <ChevronLeft aria-hidden="true" />
              <span>{t("shell.home")}</span>
            </button>
            <h2 className="sheet-title">{t(app.titleKey)}</h2>
          </header>
          <div className="sheet-body">
            <app.Component />
          </div>
        </section>
      )}
    </div>
  );
}
