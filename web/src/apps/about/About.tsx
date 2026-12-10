import { useEffect, useState } from "react";
import { api } from "../../api/client";
import type { SystemSummaryDto } from "../../api/generated/SystemSummaryDto";
import { t } from "../../i18n";
import { formatUptime } from "../../lib/uptime";
import { Logo } from "../../shell/Logo";

export function About() {
  const [summary, setSummary] = useState<SystemSummaryDto | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const load = () => api.summary().then(setSummary, () => setFailed(true));
    load();
    const timer = setInterval(load, 60_000);
    return () => clearInterval(timer);
  }, []);

  return (
    <div className="about">
      <Logo className="about-logo" />
      <h2 className="about-name">{t("app.name")}</h2>
      <p className="muted">{t("about.tagline")}</p>
      {failed && !summary && <p className="form-error">{t("common.loadFailed")}</p>}
      <dl className="about-list card">
        <div>
          <dt>{t("about.server")}</dt>
          <dd>{summary?.hostname ?? "…"}</dd>
        </div>
        <div>
          <dt>{t("about.version")}</dt>
          <dd>{__APP_VERSION__}</dd>
        </div>
        <div>
          <dt>{t("about.uptime")}</dt>
          <dd>{summary ? formatUptime(summary.uptimeSeconds) : "…"}</dd>
        </div>
      </dl>
    </div>
  );
}
