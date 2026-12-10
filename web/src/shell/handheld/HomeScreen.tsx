import { useState } from "react";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Link } from "@/api/links";
import { APPS } from "@/apps/registry";
import { locale, t } from "@/i18n";
import { NowPlaying } from "../common/player";
import { LinkDialog } from "../common/links/LinkDialog";
import { useNow } from "../common/useNow";
import { AppGrid } from "./AppGrid";
import { HomeLinks } from "./HomeLinks";
import { HomeMenu } from "./HomeMenu";
import { HomeWidgets } from "./HomeWidgets";
import { ServerCard } from "./ServerCard";
import styles from "./Handheld.module.css";

const today = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short" });

type Props = {
  summary: SystemSummaryDto | null;
  username: string;
  /** `from` is the element to focus again when the app closes (default: the focused one). */
  onOpen: (id: string, from?: HTMLElement | null) => void;
  onSignOut: () => void;
  hidden: boolean;
};

/** Springboard: date and account menu, the server card, the player while music plays, every app, link shortcuts, and the Dock. */
export function HomeScreen({ summary, username, onOpen, onSignOut, hidden }: Props) {
  const now = useNow();
  const [editing, setEditing] = useState<null | "new" | Link>(null);
  return (
    <div className={styles.home} inert={hidden}>
      <header className={styles.homeHeader}>
        <p className={styles.homeDate}>{today.format(now)}</p>
        <HomeMenu username={username} onOpen={onOpen} onSignOut={onSignOut} onAddLink={() => setEditing("new")} />
      </header>
      <ServerCard summary={summary} />
      <HomeWidgets />
      <NowPlaying className="material" />
      <AppGrid apps={APPS} onOpen={onOpen} label={t("shell.apps")} />
      <HomeLinks onEdit={setEditing} />
      <nav className={`${styles.dock} material sq`} aria-label={t("shell.dock")}>
        <AppGrid apps={APPS.filter((app) => app.pinned)} onOpen={onOpen} label={t("shell.dock")} compact />
      </nav>
      {editing && <LinkDialog link={editing === "new" ? undefined : editing} onClose={() => setEditing(null)} />}
    </div>
  );
}
