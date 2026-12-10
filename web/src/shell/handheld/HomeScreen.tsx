import { LayoutGrid, Link2, Pencil, Plus } from "@/design/icons";
import { useEffect, useState } from "react";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Link } from "@/api/links";
import { APPS } from "@/apps/registry";
import { Button, ContextMenuArea } from "@/design";
import { locale, t } from "@/i18n";
import { LinkDialog } from "../common/links/LinkDialog";
import { useNow } from "../common/useNow";
import { AppGrid } from "./AppGrid";
import { AddWidget } from "./home/AddWidget";
import { HomePager } from "./home/HomePager";
import { useHomeItems } from "./home/useHomeItems";
import { WidgetSettings } from "./home/WidgetSettings";
import { HomeMenu } from "./HomeMenu";
import edit from "./home/HomeEdit.module.css";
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

/**
 * Springboard: the date and account menu on top, the Dock always at the bottom, and between
 * them pages of the server card, widgets, player, apps and links that swipe sideways (see
 * HomePager). A long press on the background offers adding a widget or a link and editing the
 * home screen; while editing, widgets and icons wiggle and drag to new places, and Done (or
 * Escape, or a tap on empty space) ends it.
 */
export function HomeScreen({ summary, username, onOpen, onSignOut, hidden }: Props) {
  const now = useNow();
  const [editingLink, setEditingLink] = useState<null | "new" | Link>(null);
  const [editing, setEditing] = useState(false);
  const [customizing, setCustomizing] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const editHome = () => setEditing(true);
  const { items, sorting } = useHomeItems({ summary, editing, onOpen, onEditHome: editHome, onCustomize: setCustomizing, onEditLink: setEditingLink });

  useEffect(() => {
    if (!editing) return;
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && setEditing(false);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [editing]);

  return (
    <ContextMenuArea
      disabled={editing}
      items={[
        { label: t("home.addWidget"), icon: <LayoutGrid />, onSelect: () => setAdding(true) },
        { label: t("links.add"), icon: <Link2 />, onSelect: () => setEditingLink("new") },
        { label: t("home.editHome"), icon: <Pencil />, onSelect: editHome },
      ]}
    >
      <div className={styles.home} inert={hidden} data-editing={editing || undefined}>
        {editing ? (
          <header className={edit.bar}>
            <Button size="sm" icon={<Plus />} onClick={() => setAdding(true)}>{t("home.addWidget")}</Button>
            <Button size="sm" variant="primary" onClick={() => setEditing(false)}>{t("home.done")}</Button>
          </header>
        ) : (
          <header className={styles.homeHeader}>
            <p className={styles.homeDate}>{today.format(now)}</p>
            <HomeMenu username={username} onOpen={onOpen} onSignOut={onSignOut} onAddLink={() => setEditingLink("new")} onEditHome={editHome} />
          </header>
        )}
        <HomePager items={items} editing={editing} sorting={sorting} onBackground={() => setEditing(false)} label={t("shell.apps")} />
        <nav className={`${styles.dock} material sq`} aria-label={t("shell.dock")}>
          <AppGrid apps={APPS.filter((app) => app.pinned)} onOpen={onOpen} label={t("shell.dock")} compact />
        </nav>
        {editingLink && <LinkDialog link={editingLink === "new" ? undefined : editingLink} onClose={() => setEditingLink(null)} />}
        {customizing && <WidgetSettings id={customizing} onClose={() => setCustomizing(null)} />}
        {adding && <AddWidget onClose={() => setAdding(false)} />}
      </div>
    </ContextMenuArea>
  );
}
