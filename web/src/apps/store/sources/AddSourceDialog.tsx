import { useState } from "react";
import { storeApi } from "@/api/apps";
import { apiErrorText } from "@/api/errorKey";
import { Button, Dialog, Spinner, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "./Sources.module.css";

type Props = { open: boolean; onOpenChange: (open: boolean) => void; onAdded: () => void };

/** Name and address of a CasaOS-layout store; the server reads it before keeping it. */
export function AddSourceDialog({ open, onOpenChange, onAdded }: Props) {
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const close = (next: boolean) => {
    if (busy) return;
    onOpenChange(next);
    if (next) return;
    setName("");
    setUrl("");
    setError(null);
  };
  const add = () => {
    setBusy(true);
    setError(null);
    storeApi.addSource(name, url).then(
      () => (setBusy(false), close(false), onAdded()),
      (e: unknown) => (setBusy(false), setError(apiErrorText(e, {}, "apps.store.sources.failed"))),
    );
  };
  return (
    <Dialog
      open={open}
      onOpenChange={close}
      title={t("apps.store.sources.addTitle")}
      description={t("apps.store.sources.addHint")}
      actions={
        <>
          <Button disabled={busy} onClick={() => close(false)}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" disabled={busy || !name.trim() || !url.trim()} onClick={add}>
            {t("apps.store.sources.add")}
          </Button>
        </>
      }
    >
      <div className={styles.form}>
        <TextField label={t("apps.store.sources.name")} value={name} onChange={(e) => setName(e.currentTarget.value)} maxLength={40} autoFocus />
        <TextField label={t("apps.store.sources.url")} value={url} onChange={(e) => setUrl(e.currentTarget.value)} placeholder="https://…/store.zip" inputMode="url" error={error ?? undefined} />
        {busy && <Spinner label={t("apps.store.sources.reading")} />}
      </div>
    </Dialog>
  );
}
