import type { ReactNode } from "react";
import { BellRing, ChevronRight, CircleAlert, Info, TriangleAlert, X } from "@/design/icons";
import type { NotificationDto } from "@/api/generated/NotificationDto";
import { Button, EmptyState, IconButton } from "@/design";
import { locale, t } from "@/i18n";
import { relativeTime } from "@/apps/settings/account/sessionText";
import { notificationTarget, openTarget, targetLabel } from "./notificationAction";
import { notificationText } from "./notificationText";
import type { NotificationsModel } from "./useNotifications";
import styles from "./Notifications.module.css";

const LEVEL_ICONS = { info: Info, warning: TriangleAlert, critical: CircleAlert } as const;

type Props = {
  model: NotificationsModel;
  now: number;
  tasks?: ReactNode;
  onSettings?: () => void;
  /** Called after an item opened the place it is about, so the popover can close. */
  onOpened?: () => void;
};

/**
 * The center: newest first, unread marked, each with a dismiss button. A tap marks the item read
 * and, when it is about a place (an app, a Settings page, a folder), opens that place.
 */
export function NotificationList({ model, now, onSettings, onOpened, tasks }: Props) {
  const items = model.page?.items ?? [];
  return (
    <section className={styles.center} aria-label={t("notifications.title")}>
      <header className={styles.header}>
        <h2 className={styles.heading}>{t("notifications.title")}</h2>
        {items.length > 0 && (
          <span className={styles.headerActions}>
            {(model.page?.unread ?? 0) > 0 && <Button size="sm" variant="plain" onClick={model.markAllRead}>{t("notifications.markAllRead")}</Button>}
            <Button size="sm" variant="plain" onClick={model.clear}>{t("notifications.clear")}</Button>
          </span>
        )}
      </header>
      {tasks}
      {items.length === 0 ? !tasks && (
        <EmptyState icon={BellRing} title={t("notifications.empty")} description={t("notifications.emptyHint")} />
      ) : (
        <ul className={styles.list}>
          {items.map((n) => <Item key={n.id} n={n} now={now} model={model} onOpened={onOpened} />)}
        </ul>
      )}
      {onSettings && <Button size="sm" variant="plain" className={styles.settingsLink} onClick={onSettings}>{t("notifications.settings")}</Button>}
    </section>
  );
}

type ItemProps = { n: NotificationDto; now: number; model: NotificationsModel; onOpened?: () => void };

function Item({ n, now, model, onOpened }: ItemProps) {
  const Icon = LEVEL_ICONS[n.level as keyof typeof LEVEL_ICONS] ?? Info;
  const text = notificationText(n);
  const target = notificationTarget(n);
  const tap = () => {
    model.markRead(n.id);
    if (!target) return;
    openTarget(target);
    onOpened?.();
  };
  const when = relativeTime(n.createdAt, now, locale) ?? t("notifications.now");
  return (
    <li className={styles.item} data-read={n.read || undefined} data-level={n.level}>
      <button type="button" className={styles.itemBody} onClick={tap}>
        <Icon className={styles.levelIcon} aria-hidden="true" />
        <span className={styles.itemText}>
          <span className={styles.itemTitle}>{text.title}</span>
          {text.body && <span className={styles.itemBodyText}>{text.body}</span>}
          {target && (
            <span className={styles.itemAction}>
              {targetLabel(target)}
              <ChevronRight aria-hidden="true" />
            </span>
          )}
          <time className={styles.itemTime} dateTime={n.createdAt}>{when}</time>
        </span>
        {!n.read && <span className={styles.unreadDot} aria-label={t("notifications.unread")} />}
      </button>
      <IconButton size="sm" variant="ghost" label={t("notifications.dismiss")} onClick={() => model.remove(n.id)}><X aria-hidden="true" /></IconButton>
    </li>
  );
}
