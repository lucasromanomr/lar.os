import { CheckCircle2 } from "@/design/icons";
import { t } from "@/i18n";
import styles from "./Welcome.module.css";

const TIPS = ["welcome.done.tipApps", "welcome.done.tipFiles", "welcome.done.tipSearch"] as const;

/** Last step: what to try first. */
export function DoneStep() {
  return (
    <div className={styles.done}>
      <CheckCircle2 className={styles.doneIcon} aria-hidden="true" />
      <ul className={styles.tips}>
        {TIPS.map((key) => (
          <li key={key}>{t(key)}</li>
        ))}
      </ul>
    </div>
  );
}
