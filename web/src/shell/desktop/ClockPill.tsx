import { SlidersHorizontal } from "@/design/icons";
import { Popover } from "radix-ui";
import { locale, t } from "@/i18n";
import { NotificationBell } from "../common/notifications/NotificationBell";
import { useNow } from "../common/useNow";
import { isAdmin } from "@/auth/currentUser";
import { ControlCenter } from "./ControlCenter";
import styles from "./Desktop.module.css";

const time = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short" });

type Props = { username: string; onAbout: () => void; onSettings: () => void; onSignOut: () => void };

/** Bottom-right glass pill: time and date, the notification bell (administrators) and the Control Center button. */
export function ClockPill(props: Props) {
  const now = useNow();
  return (
    <div className={`${styles.clockPill} material sq`}>
      <time className={styles.clock} dateTime={now.toISOString()}>
        <span className={styles.clockTime}>{time.format(now)}</span>
        <span className={styles.clockDate}>{day.format(now)}</span>
      </time>
      <span className={styles.pillDivider} aria-hidden="true" />
      {isAdmin() && <NotificationBell className={styles.pillButton} side="top" />}
      <Popover.Root>
        <Popover.Trigger asChild>
          <button type="button" className={styles.pillButton} aria-label={t("shell.controlCenter")} title={t("shell.controlCenter")}>
            <SlidersHorizontal aria-hidden="true" />
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content side="top" align="end" sideOffset={14} collisionPadding={12} className={`${styles.popover} material-thick sq`}>
            <ControlCenter {...props} />
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    </div>
  );
}
