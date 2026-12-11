import type { NotificationDto } from "@/api/generated/NotificationDto";
import { isMessageKey, t } from "@/i18n";

/** A notification worded for the reader. */
export type NotificationText = { title: string; body: string };

/** `disk_health_failing` → `diskHealthFailing`, the catalog's key style. */
export function camelCode(code: string): string {
  return code.replace(/_([a-z0-9])/g, (_, c: string) => c.toUpperCase());
}

/**
 * Title and body from `notifications.event.<camelCode>.*`, filled with the params; a code the
 * catalog does not know yet shows the server's English message instead of a raw key.
 */
export function notificationText(n: Pick<NotificationDto, "code" | "params" | "message">): NotificationText {
  const base = `notifications.event.${camelCode(n.code)}`;
  const title = `${base}.title`;
  const body = `${base}.body`;
  if (!isMessageKey(title)) return { title: n.message, body: "" };
  return { title: t(title, n.params), body: isMessageKey(body) ? t(body, n.params) : "" };
}
