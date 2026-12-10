import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { APPS } from "@/apps/registry";
import { locale, t } from "@/i18n";
import { useNow } from "../common/useNow";
import { AppGrid } from "./AppGrid";
import { HomeMenu } from "./HomeMenu";
import { ServerCard } from "./ServerCard";
import styles from "./Handheld.module.css";

const today = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short" });

type Props = {
  summary: SystemSummaryDto | null;
  username: string;
  onOpen: (id: string) => void;
  onSignOut: () => void;
  hidden: boolean;
};

/** Springboard: date and account menu, the server card, every app, and the Dock. */
export function HomeScreen({ summary, username, onOpen, onSignOut, hidden }: Props) {
  const now = useNow();
  return (
    <div className={styles.home} inert={hidden}>
      <header className={styles.homeHeader}>
        <p className={styles.homeDate}>{today.format(now)}</p>
        <HomeMenu username={username} onOpen={onOpen} onSignOut={onSignOut} />
      </header>
      <ServerCard summary={summary} />
      <AppGrid apps={APPS} onOpen={onOpen} label={t("shell.apps")} />
      <nav className={`${styles.dock} material sq`} aria-label={t("shell.dock")}>
        <AppGrid apps={APPS.filter((app) => app.pinned)} onOpen={onOpen} label={t("shell.dock")} compact />
      </nav>
    </div>
  );
}
