import { Search } from "@/design/icons";
import { useState } from "react";
import type { ShareKindDto } from "@/api/generated/ShareKindDto";
import { remoteMountsApi } from "@/api/remoteMounts";
import { Button } from "@/design";
import { t } from "@/i18n";
import { errorMessageKey } from "../errorMessage";
import styles from "./Storage.module.css";

export type ShareBrowserProps = {
  host: string;
  kind: ShareKindDto;
  /** Called with the share or export the user picked. */
  onPick: (share: string) => void;
};

/** "Browse" asks the host which shares (SMB) or exports (NFS) it offers, as buttons to pick. */
export function ShareBrowser({ host, kind, onPick }: ShareBrowserProps) {
  const [shares, setShares] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const browse = async () => {
    setBusy(true);
    setError(null);
    try {
      setShares((await remoteMountsApi.discover({ host: host.trim(), kind })).shares);
    } catch (cause) {
      setShares(null);
      setError(t(errorMessageKey(cause)));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={styles.browser}>
      <Button size="sm" icon={<Search aria-hidden="true" />} disabled={busy || host.trim() === ""} onClick={() => void browse()}>
        {busy ? t("settings.storage.form.browsing") : t("settings.storage.form.browse")}
      </Button>
      {error && <p className={styles.errorText} role="alert">{error}</p>}
      {shares && shares.length === 0 && <p className={styles.hint}>{t("settings.storage.form.noShares")}</p>}
      {shares && shares.length > 0 && (
        <div className={styles.chips} role="group" aria-label={t("settings.storage.form.found")}>
          {shares.map((share) => <Button key={share} size="sm" variant="plain" onClick={() => onPick(share)}>{share}</Button>)}
        </div>
      )}
    </div>
  );
}
