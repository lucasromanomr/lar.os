import { Badge } from "@/design";
import { t } from "@/i18n";
import styles from "./Desktop.module.css";

/** Top-left pill with the server's name and whether it answers. */
export function StatusPill({ hostname, online }: { hostname: string; online: boolean }) {
  return (
    <div className={`${styles.statusPill} material`}>
      <span className={styles.statusDot} data-online={online} aria-hidden="true" />
      <span className={styles.statusHost}>{hostname || t("app.name")}</span>
      <Badge tone={online ? "success" : "warning"}>{online ? t("shell.online") : t("shell.offline")}</Badge>
    </div>
  );
}
