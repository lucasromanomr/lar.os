import { useState } from "react";
import { Button, Dialog } from "@/design";
import { shareLinksApi, type CreatedShareLink } from "@/api/shareLinks";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { errorText } from "../../lib/messages";
import { DEFAULT_OPTIONS, MIN_PASSWORD, optionProblem, shareUrl, toRequest } from "../../lib/shareOptions";
import { ShareForm } from "./ShareForm";
import { ShareResult } from "./ShareResult";
import styles from "./Share.module.css";

export type ShareDialogProps = { entry: FileEntry; onClose: () => void };

/** "Share Link…": pick expiry, password and limit, then show the address to send. */
export function ShareDialog({ entry, onClose }: ShareDialogProps) {
  const [options, setOptions] = useState(DEFAULT_OPTIONS);
  const [passwordOn, setPasswordOn] = useState(false);
  const [limitOn, setLimitOn] = useState(false);
  const [created, setCreated] = useState<CreatedShareLink | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const effective = { ...options, password: passwordOn ? options.password : "", maxDownloads: limitOn ? options.maxDownloads : "" };
  const problem = optionProblem(effective);
  const incomplete = (passwordOn && options.password === "") || (limitOn && options.maxDownloads === "");

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      setCreated(await shareLinksApi.create(toRequest(entry.path, effective)));
    } catch (failure) {
      setError(errorText(failure));
    }
    setBusy(false);
  };

  const errors = {
    password: problem === "password" ? t("files.share.passwordShort", { n: MIN_PASSWORD }) : undefined,
    downloads: problem === "downloads" ? t("files.share.downloadsInvalid") : undefined,
  };
  return (
    <Dialog
      open
      // While the link is being made its once-only address must not be lost: no closing.
      onOpenChange={(open) => !open && !busy && onClose()}
      title={t("files.share.title", { name: entry.name })}
      description={created ? t("files.share.readyHint") : t("files.share.hint")}
      actions={
        created ? (
          <Button variant="primary" onClick={onClose}>{t("files.share.done")}</Button>
        ) : (
          <>
            <Button disabled={busy} onClick={onClose}>{t("files.dialog.cancel")}</Button>
            <Button variant="primary" disabled={busy || Boolean(problem) || incomplete} onClick={() => void create()}>
              {t("files.share.create")}
            </Button>
          </>
        )
      }
    >
      {created ? (
        <ShareResult url={shareUrl(created.urlPath, window.location.origin)} />
      ) : (
        <ShareForm options={options} onChange={setOptions} passwordOn={passwordOn} limitOn={limitOn} onPasswordOn={setPasswordOn} onLimitOn={setLimitOn} errors={errors} />
      )}
      {error && <p role="alert" className={styles.error}>{error}</p>}
    </Dialog>
  );
}
