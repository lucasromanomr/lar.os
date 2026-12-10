import { CircleAlert, X } from "@/design/icons";
import { cx } from "@/design";
import { t } from "@/i18n";
import styles from "./Notice.module.css";

/** Short message floating over the top of the content, for failed actions. */
export function Notice({ text, onDismiss }: { text: string; onDismiss: () => void }) {
  return (
    <div role="alert" className={cx(styles.notice, "material-thick", "sq")}>
      <CircleAlert className={styles.icon} aria-hidden="true" />
      <span>{text}</span>
      <button type="button" className={styles.close} aria-label={t("files.preview.close")} onClick={onDismiss}>
        <X aria-hidden="true" />
      </button>
    </div>
  );
}
