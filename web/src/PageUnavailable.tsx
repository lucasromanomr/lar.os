import { CloudOff } from "@/design/icons";
import { Button, EmptyState } from "./design";
import { t } from "./i18n";
import { Wallpaper } from "./shell/common/Wallpaper";
import styles from "./App.module.css";

/** Keeps a retry action available when the server or a page's code cannot be loaded. */
export function PageUnavailable({ onRetry }: { onRetry: () => void }) {
  return (
    <>
      <Wallpaper />
      {/* Keep the retry controls above the fixed wallpaper. */}
      <main className={`centered-screen ${styles.overWallpaper}`}>
        <div className={`${styles.card} material-thick sq`}>
          <EmptyState icon={CloudOff} title={t("app.unreachable")} actions={<Button variant="primary" onClick={onRetry}>{t("common.retry")}</Button>} />
        </div>
      </main>
    </>
  );
}
