import { RefreshCw, ShareIos, Smartphone, SquarePlus, X } from "@/design/icons";
import { useState } from "react";
import { Button, Dialog, IconButton, cx } from "@/design";
import { t } from "@/i18n";
import { applyUpdate, dismissInstall, promptInstall, shouldOfferInstall, usePwaState } from "./pwaStore";
import styles from "./Pwa.module.css";

/**
 * The install offer (one button on Android and desktop Chrome, a short guide on iPhone and
 * iPad) and the "new version" notice. Both sit at the top centre, inside the safe area.
 */
export function PwaPrompts() {
  const pwa = usePwaState();
  const [guide, setGuide] = useState(false);

  const install = () => {
    if (pwa.canPrompt) void promptInstall().catch(() => undefined);
    else setGuide(true);
  };

  return (
    <div className={styles.stack} aria-live="polite">
      {pwa.updateReady && (
        <div className={cx(styles.card, "sq material-thick")} role="status">
          <RefreshCw aria-hidden="true" className={styles.icon} />
          <span className={styles.text}>{t("pwa.update")}</span>
          <Button size="sm" variant="primary" onClick={applyUpdate}>{t("pwa.reload")}</Button>
        </div>
      )}
      {shouldOfferInstall(pwa) && (
        <div className={cx(styles.card, "sq material-thick")}>
          <Smartphone aria-hidden="true" className={styles.icon} />
          <span className={styles.text}>
            <strong>{t("pwa.install.title")}</strong>
            <span className={styles.hint}>{t("pwa.install.hint")}</span>
          </span>
          <Button size="sm" variant="primary" onClick={install}>{t("pwa.install.action")}</Button>
          <IconButton label={t("pwa.install.later")} variant="ghost" onClick={dismissInstall}>
            <X aria-hidden="true" />
          </IconButton>
        </div>
      )}
      <Dialog
        open={guide}
        onOpenChange={setGuide}
        title={t("pwa.ios.title")}
        actions={<Button variant="primary" onClick={() => setGuide(false)}>{t("pwa.ios.done")}</Button>}
      >
        <ol className={styles.steps}>
          <li><ShareIos aria-hidden="true" />{t("pwa.ios.step1")}</li>
          <li><SquarePlus aria-hidden="true" />{t("pwa.ios.step2")}</li>
          <li><Smartphone aria-hidden="true" />{t("pwa.ios.step3")}</li>
        </ol>
      </Dialog>
    </div>
  );
}
