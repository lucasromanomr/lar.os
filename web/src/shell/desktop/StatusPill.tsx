import { Search } from "@/design/icons";
import { Badge, IconButton } from "@/design";
import { t } from "@/i18n";
import { openGlobalSearch } from "../common/search/GlobalSearch";
import styles from "./Desktop.module.css";

/** Top-left pill with the server's name, whether it answers, and the search button (for touch, where ⌘K is out of reach). */
export function StatusPill({ hostname, online }: { hostname: string; online: boolean }) {
  return (
    <div className={`${styles.pill} ${styles.statusPill} material sq`} role="group" aria-label={t("shell.server")}>
      <span className={styles.statusDot} data-online={online} aria-hidden="true" />
      <span className={styles.statusHost}>{hostname || t("app.name")}</span>
      <Badge tone={online ? "success" : "warning"}>{online ? t("shell.online") : t("shell.offline")}</Badge>
      <IconButton label={t("palette.open")} size="sm" variant="ghost" onClick={openGlobalSearch}>
        <Search aria-hidden="true" />
      </IconButton>
    </div>
  );
}
