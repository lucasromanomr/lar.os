import { ListGroup, ListRow, Panel } from "@/design";
import { t } from "@/i18n";
import { formatUptime } from "@/lib/uptime";
import { Logo } from "@/shell/common/Logo";
import { useSummary } from "@/shell/common/useSummary";
import styles from "./About.module.css";

/** Name, version and uptime of this server. */
export function About() {
  const summary = useSummary();
  return (
    <Panel>
      <div className={styles.about}>
        <Logo size={88} />
        <h2 className={styles.name}>{t("app.name")}</h2>
        <p className={styles.tagline}>{t("about.tagline")}</p>
        <ListGroup className={styles.list}>
          <ListRow title={t("about.server")} trailing={summary?.hostname ?? "…"} />
          <ListRow title={t("about.version")} trailing={__APP_VERSION__} />
          <ListRow title={t("about.uptime")} trailing={summary ? formatUptime(summary.uptimeSeconds) : "…"} />
        </ListGroup>
      </div>
    </Panel>
  );
}
