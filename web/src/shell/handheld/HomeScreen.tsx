import { LayoutGrid, Link2, Pencil, Plus } from "@/design/icons";
import { useEffect, useState } from "react";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Link } from "@/api/links";
import { APPS } from "@/apps/registry";
import { Button, ContextMenuArea } from "@/design";
import { locale, t } from "@/i18n";
import { NowPlaying } from "../common/player";
import { LinkDialog } from "../common/links/LinkDialog";
import { useNow } from "../common/useNow";
import { AppGrid } from "./AppGrid";
import { AddWidget } from "./home/AddWidget";
import { move, ordered } from "./home/homeLayout";
import { updateHome, useHomeLayout } from "./home/homeStore";
import { WidgetSettings } from "./home/WidgetSettings";
import { HomeLinks } from "./HomeLinks";
import { HomeMenu } from "./HomeMenu";
import { HomeWidgets } from "./HomeWidgets";
import { ServerCard } from "./ServerCard";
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
 * Springboard: date and account menu, the server card, this device's widgets, the player while
 * music plays, every app, link shortcuts, and the Dock. A long press on the background offers
 * adding a widget or a link and editing the home screen; while editing, widgets and icons
 * wiggle and drag to new places, and Done (or Escape, or a tap on the background) ends it.
 */
export function HomeScreen({ summary, username, onOpen, onSignOut, hidden }: Props) {
  const now = useNow();
  const [editingLink, setEditingLink] = useState<null | "new" | Link>(null);
  const [editing, setEditing] = useState(false);
  const [customizing, setCustomizing] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const apps = ordered(APPS, useHomeLayout().apps);
  const moveApp = (from: number, to: number) => updateHome((layout) => ({ ...layout, apps: move(apps.map((app) => app.id), from, to) }));
  const editHome = () => setEditing(true);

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
      {/* oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions -- a tap on empty space ends editing; Escape and Done do it from the keyboard */}
      <div className={styles.home} inert={hidden} data-editing={editing || undefined} onClick={(e) => editing && e.target === e.currentTarget && setEditing(false)}>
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
        <ServerCard summary={summary} />
        <HomeWidgets summary={summary} editing={editing} onEditHome={editHome} onCustomize={setCustomizing} />
        <NowPlaying className="material" />
        <AppGrid apps={apps} onOpen={onOpen} label={t("shell.apps")} editing={editing} onEditHome={editHome} onMove={moveApp} />
        <HomeLinks onEdit={setEditingLink} />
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
