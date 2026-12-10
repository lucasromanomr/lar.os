import { Check, Copy } from "@/design/icons";
import { useState } from "react";
import { Button, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "./Share.module.css";

/** The new link's address with a Copy button. It is shown only now: the server keeps a hash. */
export function ShareResult({ url }: { url: string }) {
  const [copy, setCopy] = useState<"idle" | "copied" | "failed">("idle");
  const copied = copy === "copied";
  const onCopy = async () => {
    try {
      await navigator.clipboard.writeText(url);
      setCopy("copied");
    } catch {
      // No clipboard over plain HTTP on some browsers: ask to copy from the field by hand.
      setCopy("failed");
    }
  };
  return (
    <div className={styles.form}>
      <div className={styles.copyRow}>
        <TextField label={t("files.share.link")} hideLabel readOnly value={url} onFocus={(event) => event.currentTarget.select()} className={styles.url} />
        <Button variant="primary" icon={copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={() => void onCopy()}>
          {copied ? t("files.share.copied") : t("files.share.copy")}
        </Button>
      </div>
      <p className={styles.note}>{copy === "failed" ? t("files.share.copyFailed") : t("files.share.onlyNow")}</p>
    </div>
  );
}
