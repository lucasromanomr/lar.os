import { createContext, type ReactNode, useCallback, useContext, useState } from "react";
import { Toast } from "radix-ui";
import { cx, IconButton } from "@/design";
import { X } from "@/design/icons";
import { t } from "@/i18n";
import { ActivityRow } from "./ActivityRow";
import styles from "./Activity.module.css";

/** All accounts can receive local feedback. Only admins subscribe to server activity. */
export function ShellToasts({ children }: { children: ReactNode }) {
  return (
    <Toast.Provider label={t("activity.title")} swipeDirection="up" duration={6000}>
      <LocalFeedback>{children}</LocalFeedback>
      <Toast.Viewport label={t("activity.title")} className={styles.viewport} />
    </Toast.Provider>
  );
}

type Notice = { title: string; subtitle: string };
const Feedback = createContext<(notice: Notice) => void>(() => undefined);

export function useFeedback() {
  return useContext(Feedback);
}

function LocalFeedback({ children }: { children: ReactNode }) {
  const [notice, setNotice] = useState<(Notice & { id: number }) | null>(null);
  const show = useCallback((next: Notice) => setNotice((previous) => ({ ...next, id: (previous?.id ?? 0) + 1 })), []);
  return (
    <Feedback value={show}>
      {children}
      {notice && (
        <Toast.Root key={notice.id} duration={3000} className={cx(styles.banner, "material-thick sq")}>
          <ActivityRow state="success" title={notice.title} subtitle={notice.subtitle} />
          <Toast.Close asChild>
            <IconButton size="sm" variant="ghost" label={t("activity.hide")}><X aria-hidden="true" /></IconButton>
          </Toast.Close>
        </Toast.Root>
      )}
    </Feedback>
  );
}
