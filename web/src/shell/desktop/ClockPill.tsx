import { SlidersHorizontal } from "@/design/icons";
import { Popover } from "radix-ui";
import { locale, t } from "@/i18n";
import { NotificationBell } from "../common/notifications/NotificationBell";
import { useNow } from "../common/useNow";
import { isAdmin } from "@/auth/currentUser";
import { ControlCenter } from "./ControlCenter";
import { TailscaleIndicator } from "./TailscaleIndicator";
import styles from "./Desktop.module.css";

const time = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short" });

type Props = { username: string; onAbout: () => void; onSettings: () => void; onRemoteAccess: () => void; onSignOut: () => void };

/** Top-right glass pill with the clock, network status, notifications and Control Center. */
export function ClockPill({ onRemoteAccess, ...account }: Props) {
  const now = useNow();
  const admin = isAdmin();
  return (
    <div className={`${styles.pill} ${styles.clockPill} material sq`}>
      <time className={styles.clock} dateTime={now.toISOString()}>
        <span className={styles.clockTime}>{time.format(now)}</span>
        <span className={styles.clockDate}>{day.format(now)}</span>
      </time>
      <span className={styles.pillDivider} aria-hidden="true" />
      {admin && <TailscaleIndicator onOpen={onRemoteAccess} />}
      {admin && <NotificationBell className={styles.pillButton} side="bottom" />}
      <Popover.Root>
        <Popover.Trigger asChild>
          <button type="button" className={styles.pillButton} aria-label={t("shell.controlCenter")} title={t("shell.controlCenter")}>
            <SlidersHorizontal aria-hidden="true" />
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content side="bottom" align="end" sideOffset={8} collisionPadding={12} className={`${styles.popover} material-thick sq`}>
            <ControlCenter {...account} />
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    </div>
  );
}
