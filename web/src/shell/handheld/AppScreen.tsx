import { X } from "@/design/icons";
import { Suspense, useMemo } from "react";
import { AppHostContext } from "@/apps/host";
import type { AppManifest } from "@/apps/types";
import { IconButton, Spinner } from "@/design";
import { t } from "@/i18n";
import { useEdgeSwipe } from "./useEdgeSwipe";
import styles from "./Handheld.module.css";

/** An app in full screen with a title bar and a close button; swipe from the left edge closes. */
export function AppScreen({ app, onClose }: { app: AppManifest; onClose: () => void }) {
  const host = useMemo(() => ({ layout: "screen" as const, close: onClose }), [onClose]);
  const swipe = useEdgeSwipe(onClose);
  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Escape/backdrop close a modal dialog
    <section
      className={styles.screen}
      role="dialog"
      aria-modal="true"
      aria-label={t(app.titleKey)}
      onKeyDown={(event) => event.key === "Escape" && onClose()}
      {...swipe}
    >
      <header className={styles.screenBar}>
        <span className={styles.screenSpacer} aria-hidden="true" />
        <h1 className={styles.screenTitle}>{t(app.titleKey)}</h1>
        <IconButton label={t("window.close")} onClick={onClose} autoFocus>
          <X aria-hidden="true" />
        </IconButton>
      </header>
      <div className={styles.screenBody}>
        <AppHostContext value={host}>
          <Suspense fallback={<Spinner label={t("common.loading")} className={styles.loading} />}>
            <app.Component />
          </Suspense>
        </AppHostContext>
      </div>
    </section>
  );
}
