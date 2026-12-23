import { useState } from "react";
import { IconButton } from "@/design";
import { Copy } from "@/design/icons";
import { t } from "@/i18n";
import { copyText } from "@/lib/clipboard/copyText";
import { AddressHostname } from "./AddressHostname";
import { addressOpenUrl } from "./addressPresentation";
import styles from "./AppAddressRow.module.css";

/** Shows one address managed on Cloudflare without offering LarOS editing actions. */
export function HandMadeAddress({ hostname, webPath }: { hostname: string; webPath?: string }) {
  const [copy, setCopy] = useState<"ok" | "error" | null>(null);
  const address = `https://${hostname}`;
  return <span className={styles.handMade}>
    <span className={styles.handMadeText}>
      <a className={styles.address} href={addressOpenUrl(address, webPath)} aria-label={hostname} target="_blank" rel="noopener noreferrer">
        <AddressHostname hostname={hostname} />
      </a>
      <span className={styles.notice}>{t("appAddresses.rows.handMade")}</span>
      {copy && <span role="status">{t(copy === "ok" ? "appAddresses.rows.copied" : "appAddresses.rows.copyFailed")}</span>}
    </span>
    <IconButton variant="ghost" label={t("appAddresses.rows.copyNamed", { hostname })}
      onClick={(event) => { void copyText(address, event.currentTarget).then((ok) => setCopy(ok ? "ok" : "error")); }}>
      <Copy aria-hidden="true" />
    </IconButton>
  </span>;
}
