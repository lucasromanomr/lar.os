import type { CreatedApiTokenDto } from "@/api/generated/CreatedApiTokenDto";
import { t } from "@/i18n";
import styles from "./Api.module.css";
import { CopyButton } from "./CopyButton";
import { curlExample, mcpCommand } from "./tokenText";

/** A token just made: its secret, shown this once, and an example call to try it. */
export function SecretView({ made }: { made: CreatedApiTokenDto }) {
  const example = curlExample(window.location.origin, made.secret);
  return (
    <>
      <p className={styles.warning}>{t("settings.api.secret.once")}</p>
      <pre className={styles.secretBox} aria-label={t("settings.api.secret.label")}>{made.secret}</pre>
      <div className={styles.actions}>
        <CopyButton text={made.secret} label={t("settings.api.secret.copy")} />
        <CopyButton text={example} label={t("settings.api.secret.copyExample")} />
        <CopyButton text={mcpCommand(window.location.origin, made.secret)} label={t("settings.api.secret.copyMcp")} />
      </div>
    </>
  );
}
