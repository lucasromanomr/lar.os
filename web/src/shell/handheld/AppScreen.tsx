import { X } from "@/design/icons";
import { appTitle } from "@/apps/registry";
import { Suspense, useEffect, useMemo, useState } from "react";
import { AppHostContext } from "@/apps/host";
import type { AppManifest } from "@/apps/types";
import { IconButton, Spinner } from "@/design";
import { t } from "@/i18n";
import { noteOpening, recoverFromStaleBuild } from "@/lib/staleBuild";
import { AppFailed } from "../common/AppFailed";
import { Isolate } from "../common/Isolate";
import { useEdgeSwipe } from "./useEdgeSwipe";
import styles from "./Handheld.module.css";

/** Longest closing animation plus margin: the screen goes even if no end event came. */
const CLOSE_FALLBACK_MS = 500;

/**
 * An app in full screen with a title bar and a close button; swipe from the left edge closes.
 * Closing slides the screen away first and calls `onClose` when that ends.
 */
export function AppScreen({ app, onClose }: { app: AppManifest; onClose: () => void }) {
  const [leaving, setLeaving] = useState(false);
  useEffect(() => noteOpening(app.id), [app.id]);
  const close = useMemo(() => () => setLeaving(true), []);
  useEffect(() => {
    if (!leaving) return;
    const timer = setTimeout(onClose, CLOSE_FALLBACK_MS);
    return () => clearTimeout(timer);
  }, [leaving, onClose]);
  const host = useMemo(() => ({ layout: "screen" as const, close }), [close]);
  const swipe = useEdgeSwipe(close);
  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Escape/backdrop close a modal dialog
    <section
      className={styles.screen}
      role="dialog"
      aria-modal="true"
      aria-label={appTitle(app)}
      data-leaving={leaving || undefined}
      onAnimationEnd={(event) => leaving && event.target === event.currentTarget && onClose()}
      onKeyDown={(event) => event.key === "Escape" && close()}
      {...swipe}
    >
      <header className={styles.screenBar}>
        <span className={styles.screenSpacer} aria-hidden="true" />
        <h1 className={styles.screenTitle}>{appTitle(app)}</h1>
        <IconButton label={t("window.close")} size="window" onClick={close} autoFocus>
          <X aria-hidden="true" />
        </IconButton>
      </header>
      <div className={styles.screenBody}>
        <AppHostContext value={host}>
          <Isolate name={app.id} fallback={<AppFailed />} onError={recoverFromStaleBuild}>
            <Suspense fallback={<Spinner label={t("common.loading")} className={styles.loading} />}>
              <app.Component />
            </Suspense>
          </Isolate>
        </AppHostContext>
      </div>
    </section>
  );
}
