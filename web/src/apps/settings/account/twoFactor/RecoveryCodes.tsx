import { useState } from "react";
import { Button } from "@/design";
import { Check, Copy, Download } from "@/design/icons";
import { t } from "@/i18n";
import { codesAsText } from "./recoveryText";
import styles from "./TwoFactor.module.css";

/** The recovery codes, shown once, with ways to keep them: copy or save as a text file. */
export function RecoveryCodes({ codes }: { codes: readonly string[] }) {
  const [copied, setCopied] = useState(false);
  const text = codesAsText(t("settings.account.twoFactor.codes.fileHeading"), codes);
  const copy = () => void navigator.clipboard?.writeText(text).then(() => setCopied(true));
  const download = () => {
    const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
    const link = document.createElement("a");
    link.href = url;
    link.download = "laros-recovery-codes.txt";
    link.click();
    URL.revokeObjectURL(url);
  };
  return (
    <div className={styles.codesBox}>
      <ul className={styles.codes} aria-label={t("settings.account.twoFactor.codes.title")}>
        {codes.map((code) => <li key={code}>{code}</li>)}
      </ul>
      <div className={styles.codeActions}>
        <Button icon={copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={copy}>
          {t(copied ? "settings.account.twoFactor.codes.copied" : "settings.account.twoFactor.codes.copy")}
        </Button>
        <Button icon={<Download aria-hidden="true" />} onClick={download}>{t("settings.account.twoFactor.codes.download")}</Button>
      </div>
    </div>
  );
}
