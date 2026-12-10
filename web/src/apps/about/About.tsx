import { useEffect, useState } from "react";
import { api } from "../../api/client";
import type { SystemSummaryDto } from "../../api/generated/SystemSummaryDto";
import { locale, t } from "../../i18n";
import { formatBytes } from "../../lib/format";
import { formatUptime } from "../../lib/uptime";
import { useWindow } from "../../shell/context";
import { AboutIcon } from "../../shell/icons";
import { Toolbar } from "../../shell/Toolbar";

export function About() {
  const win = useWindow();
  const [summary, setSummary] = useState<SystemSummaryDto | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const load = () => api.summary().then(setSummary, () => setFailed(true));
    load();
    const timer = setInterval(load, 60_000);
    return () => clearInterval(timer);
  }, []);

  const rows: [string, string][] = [
    [t("about.server"), summary?.hostname ?? "…"],
    [t("about.uptime"), summary ? formatUptime(summary.uptimeSeconds) : "…"],
    [t("about.memory"), summary ? formatBytes(summary.memoryTotalBytes, locale) : "…"],
    [
      t("about.load"),
      summary ? summary.load.map((l) => l.toLocaleString(locale, { maximumFractionDigits: 2 })).join("  ") : "…",
    ],
    [t("about.version"), __APP_VERSION__],
  ];

  return (
    <div className="about">
      <Toolbar />
      <div className="about-body">
        <span className="about-icon">
          <AboutIcon />
        </span>
        <h2 className="about-name">{t("app.name")}</h2>
        <p className="about-tagline">{t("about.tagline")}</p>
        {failed && !summary && <p className="form-error">{t("common.loadFailed")}</p>}
        <dl className="about-list">
          {rows.map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd className="num">{v}</dd>
            </div>
          ))}
        </dl>
        {win.mode === "desktop" && (
          <button type="button" className="btn sq" onClick={() => win.openApp("settings")}>
            {t("about.openSettings")}
          </button>
        )}
      </div>
    </div>
  );
}
