import { useCallback } from "react";
import { notificationsApi } from "@/api/notifications";
import shared from "../Settings.module.css";
import { useResource } from "../useResource";
import { ChannelsGroup } from "./ChannelsGroup";
import { MailGroup } from "./MailGroup";
import { QuietHoursGroup } from "./QuietHoursGroup";

/** Notifications: where they go (Telegram, email, webhooks), the mail server and quiet hours. */
export function NotificationsPage() {
  // One copy of the delivery settings: each group saves both halves, so they must agree.
  const load = useCallback(() => notificationsApi.delivery(), []);
  const delivery = useResource(load);
  return (
    <div className={shared.page}>
      <ChannelsGroup />
      <MailGroup delivery={delivery} />
      <QuietHoursGroup delivery={delivery} />
    </div>
  );
}
