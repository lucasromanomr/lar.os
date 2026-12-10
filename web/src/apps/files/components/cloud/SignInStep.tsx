import { ExternalLink } from "@/design/icons";
import { Button, Segmented, TextArea, TextField } from "@/design";
import { t } from "@/i18n";
import type { ConnectDrive } from "../../hooks/useConnectDrive";
import { looksLikeReturnAddress } from "../../lib/cloudDrive";
import styles from "./Cloud.module.css";

const RCLONE_COMMAND = 'rclone authorize "drive" "<client id>" "<client secret>"';

/** Second step: open Google's page, then paste the address the browser ended on (or a token). */
export function SignInStep({ flow }: { flow: ConnectDrive }) {
  const { signIn, mode, pasted } = flow;
  const wrongLooking = mode === "address" && pasted.trim() !== "" && !looksLikeReturnAddress(pasted);
  return (
    <div className={styles.form}>
      <Segmented label={t("files.cloud.method")} value={mode} onChange={flow.setMode}
        options={[{ value: "address", label: t("files.cloud.method.address") }, { value: "token", label: t("files.cloud.method.token") }]} />
      {mode === "address" ? (
        <>
          <ol className={styles.steps}>
            <li>
              {signIn ? (
                <a className={styles.open} href={signIn.authUrl} target="_blank" rel="noopener noreferrer">
                  <ExternalLink aria-hidden="true" />
                  {t("files.cloud.openGoogle")}
                </a>
              ) : (
                t("files.cloud.openGoogle")
              )}
            </li>
            <li>{t("files.cloud.step.allow")}</li>
            <li>{t("files.cloud.step.copy")}</li>
          </ol>
          <TextField label={t("files.cloud.address")} value={pasted} autoComplete="off" spellCheck={false}
            placeholder="http://127.0.0.1:53682/?state=…&code=…" onChange={(e) => flow.setPasted(e.currentTarget.value)}
            error={wrongLooking ? t("files.cloud.addressHint") : undefined} />
          <p className={styles.restart}>
            {t("files.cloud.expiredHint")}
            <Button variant="plain" size="sm" disabled={flow.busy} onClick={() => void flow.restart()}>{t("files.cloud.restart")}</Button>
          </p>
        </>
      ) : (
        <>
          <p className={styles.note}>{t("files.cloud.tokenHint")}</p>
          <code className={styles.command}>{RCLONE_COMMAND}</code>
          <TextArea label={t("files.cloud.token")} code rows={4} value={pasted} onChange={(e) => flow.setPasted(e.currentTarget.value)} />
        </>
      )}
    </div>
  );
}
