import { Check, Copy, ShareIos } from "@/design/icons";
import { type MouseEvent, useState } from "react";
import { Button, TextField } from "@/design";
import { t } from "@/i18n";
import { copyText } from "@/lib/clipboard/copyText";
import styles from "./Share.module.css";

/** The new link's address with a Copy button. It is shown only now: the server keeps a hash. */
export function ShareResult({ url, note }: { url: string; note?: string }) {
  const [copy, setCopy] = useState<"idle" | "copied" | "failed">("idle");
  const [sharing, setSharing] = useState<"idle" | "pending" | "failed">("idle");
  const onShare = async () => {
    setSharing("pending");
    try {
      await navigator.share({ url });
      setSharing("idle");
    } catch (error) {
      setSharing(error instanceof DOMException && error.name === "AbortError" ? "idle" : "failed");
    }
  };
  const copied = copy === "copied";
  const onCopy = async (event: MouseEvent<HTMLButtonElement>) => {
    // When even the fallback fails, the screen asks to copy from the field by hand.
    const ok = await copyText(url, event.currentTarget);
    if (ok) setSharing("idle");
    setCopy(ok ? "copied" : "failed");
  };
  return (
    <div className={styles.form}>
      <div className={styles.copyRow}>
        <TextField label={t("files.share.link")} hideLabel readOnly value={url} onFocus={(event) => event.currentTarget.select()} className={styles.url} />
        <Button variant="primary" icon={copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={(event) => void onCopy(event)}>
          {copied ? t("files.share.copied") : t("files.share.copy")}
        </Button>
      </div>
      {supportsSharing(url) && (
        <Button icon={<ShareIos aria-hidden="true" />} disabled={sharing === "pending"} onClick={() => void onShare()}>
          {t("files.share.withDevice")}
        </Button>
      )}
      {sharing === "failed" && <p role="alert" className={styles.note}>{t("files.share.deviceFailed")}</p>}
      <p className={styles.note}>{copy === "failed" ? t("files.share.copyFailed") : note ?? t("files.share.onlyNow")}</p>
    </div>
  );
}

function supportsSharing(url: string) {
  try {
    return typeof navigator.share === "function" && (navigator.canShare?.({ url }) ?? true);
  } catch {
    return false;
  }
}
