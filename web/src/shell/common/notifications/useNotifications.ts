import { useCallback, useEffect, useRef, useState } from "react";
import type { NotificationPageDto } from "@/api/generated/NotificationPageDto";
import { notificationsApi } from "@/api/notifications";

/** How often the center asks for news while the page is visible. */
const POLL_MS = 30_000;

/** The center's data and its actions; every action updates the list right away. */
export type NotificationsModel = {
  page: NotificationPageDto | null;
  refresh: () => Promise<void>;
  markRead: (id: number) => void;
  markAllRead: () => void;
  remove: (id: number) => void;
  clear: () => void;
};

/**
 * Loads the newest notifications and asks again every 30 s while the page is visible, and when
 * it becomes visible again.
 */
// shortcut: polling, not a stream; a server event shows up to 30 s late.
export function useNotifications(): NotificationsModel {
  const [page, setPage] = useState<NotificationPageDto | null>(null);
  const ticket = useRef(0);

  const refresh = useCallback(() => {
    const mine = ++ticket.current;
    return notificationsApi.list().then(
      (next) => {
        if (mine === ticket.current) setPage(next);
      },
      () => {
        // Offline or signed out: keep what is shown; the next poll tries again.
      },
    );
  }, []);

  useEffect(() => {
    void refresh();
    const timer = setInterval(() => document.visibilityState === "visible" && void refresh(), POLL_MS);
    const onVisible = () => document.visibilityState === "visible" && void refresh();
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [refresh]);

  /** Applies `change` now, then sends `call`; a failed call reloads the truth. */
  const optimistic = useCallback((change: (p: NotificationPageDto) => NotificationPageDto, call: () => Promise<unknown>) => {
    ticket.current++;
    setPage((p) => (p ? change(p) : p));
    call().catch(() => void refresh());
  }, [refresh]);

  const markRead = useCallback((id: number) => optimistic((p) => {
    const target = p.items.find((n) => n.id === id);
    if (!target || target.read) return p;
    return { items: p.items.map((n) => (n.id === id ? { ...n, read: true } : n)), unread: Math.max(0, p.unread - 1) };
  }, () => notificationsApi.markRead(id)), [optimistic]);

  const markAllRead = useCallback(() => optimistic(
    (p) => ({ items: p.items.map((n) => ({ ...n, read: true })), unread: 0 }),
    () => notificationsApi.markAllRead(),
  ), [optimistic]);

  const remove = useCallback((id: number) => optimistic((p) => {
    const target = p.items.find((n) => n.id === id);
    const unread = target && !target.read ? p.unread - 1 : p.unread;
    return { items: p.items.filter((n) => n.id !== id), unread: Math.max(0, unread) };
  }, () => notificationsApi.remove(id)), [optimistic]);

  const clear = useCallback(() => optimistic(() => ({ items: [], unread: 0 }), () => notificationsApi.clear()), [optimistic]);

  return { page, refresh, markRead, markAllRead, remove, clear };
}
