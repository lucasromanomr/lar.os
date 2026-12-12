import { useState } from "react";
import type { AppSettingsDto } from "@/api/appJobs";
import { IconButton, ListGroup, ListRow } from "@/design";
import { Check, Copy } from "@/design/icons";
import { t } from "@/i18n";
import type { OpenableApp } from "@/lib/serverUrl/appOpenUrl";
import { webAccessUrl } from "./accessAddress";
import styles from "./WebAccess.module.css";

/** Web address for the current host, updated when the app pane receives its gateway routes. */
export function WebAccess({ app, settings }: { app: OpenableApp; settings: AppSettingsDto }) {
  const address = webAccessUrl(app, settings);
  const [result, setResult] = useState<{ address: string; copied: boolean } | null>(null);
  const copy = async (url: string) => {
    try {
      await navigator.clipboard.writeText(url);
      setResult({ address: url, copied: true });
    } catch {
      setResult({ address: url, copied: false });
    }
  };
  const status = result?.address === address ? result.copied : undefined;
  return (
    <ListGroup footer={status !== undefined && (
      <span role="status">{t(status ? "installed.defaults.copied" : "installed.defaults.copyFailed")}</span>
    )}>
      <ListRow
        title={t("installed.defaults.access")}
        subtitle={address ? (
          <a className={styles.address} href={address} target="_blank" rel="noopener noreferrer">{address}</a>
        ) : (
          <span className={styles.notice}>{t(app.webPort === null ? "installed.defaults.noAddress" : "installed.defaults.unknownAddress")}</span>
        )}
        trailing={address ? (
          <IconButton label={t("installed.defaults.copy")} onClick={() => void copy(address)}>
            {status ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
          </IconButton>
        ) : undefined}
      />
    </ListGroup>
  );
}
