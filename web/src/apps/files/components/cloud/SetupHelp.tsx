import { t } from "@/i18n";
import styles from "./Cloud.module.css";

const CONSOLE_URL = "https://console.cloud.google.com/";
const GUIDE_URL = "https://rclone.org/drive/#making-your-own-client-id";
const STEPS = ["project", "api", "audience", "scope", "client", "publish"] as const;

/** One-time steps to create the person's own Google OAuth client ("Desktop app"). */
export function SetupHelp() {
  return (
    <details className={styles.help}>
      <summary>{t("files.cloud.help.title")}</summary>
      <ol>
        {STEPS.map((step) => <li key={step}>{t(`files.cloud.help.${step}`)}</li>)}
      </ol>
      <p>
        <a href={CONSOLE_URL} target="_blank" rel="noopener noreferrer">{t("files.cloud.help.console")}</a>
        {" · "}
        <a href={GUIDE_URL} target="_blank" rel="noopener noreferrer">{t("files.cloud.help.guide")}</a>
      </p>
    </details>
  );
}
