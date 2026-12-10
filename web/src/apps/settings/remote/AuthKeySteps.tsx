import { ClipboardPaste, ExternalLink } from "@/design/icons";
import { t } from "@/i18n";
import styles from "./Remote.module.css";
import { TAILSCALE_KEYS_URL } from "./status";

type Props = {
  /** Called with the clipboard text when the person taps Paste. */
  onPaste: (text: string) => void;
};

/** Whether this browser lets the page read the clipboard (secure contexts only). */
function canPaste(): boolean {
  return typeof navigator !== "undefined" && typeof navigator.clipboard?.readText === "function";
}

/**
 * Three short steps to get an auth key: open Tailscale's keys page in a new tab, generate a key,
 * come back and paste it. The link goes straight to the page with the Generate button.
 */
export function AuthKeySteps({ onPaste }: Props) {
  const paste = () => {
    void navigator.clipboard.readText().then((text) => onPaste(text.trim()), () => {
      // Permission refused: the field stays focusable for a normal paste.
    });
  };
  return (
    <div className={`${styles.steps} sq`}>
      <ol className={styles.stepList}>
        <li>{t("settings.remote.tailscale.step1")}</li>
        <li>{t("settings.remote.tailscale.step2")}</li>
        <li>{t("settings.remote.tailscale.step3")}</li>
      </ol>
      <div className={styles.stepActions}>
        <a className={`${styles.linkButton} sq`} href={TAILSCALE_KEYS_URL} target="_blank" rel="noreferrer noopener"
         >
          <ExternalLink aria-hidden="true" />
          {t("settings.remote.tailscale.openKeys")}
        </a>
        {canPaste() && (
          <button type="button" className={`${styles.linkButton} ${styles.quiet} sq`} onClick={paste}>
            <ClipboardPaste aria-hidden="true" />
            {t("settings.remote.tailscale.paste")}
          </button>
        )}
      </div>
    </div>
  );
}
