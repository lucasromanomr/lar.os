import { useState } from "react";
import { fileRequestsApi, type CreatedFileRequestDto } from "@/api/fileRequests";
import { Button, ChoiceField, QrCode, Select, Sheet, SheetFooter } from "@/design";
import { t } from "@/i18n";
import { errorText } from "../lib/messages";
import { shareUrl } from "../lib/shareOptions";
import { ShareResult } from "../components/share/ShareResult";
import { DAY, MIB, bytes, reachability } from "./options";
import { RequestList } from "./RequestList";
import styles from "./Requests.module.css";

type Props = { onClose: () => void; onFolder: (path: string) => void };
const choices = (sizes: number[]) => sizes.map((size) => ({ value: String(size), label: bytes(size * MIB) }));

/** A request creates a fresh inbox. It cannot accidentally expose the folder being browsed. */
export function RequestSheet({ onClose, onFolder }: Props) {
  const [days, setDays] = useState("7");
  const [perFile, setPerFile] = useState("100");
  const [total, setTotal] = useState("1024");
  const [created, setCreated] = useState<CreatedFileRequestDto>();
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const url = created && shareUrl(created.urlPath, window.location.origin);

  const create = async () => {
    setSaving(true);
    setError("");
    try {
      setCreated(await fileRequestsApi.create({
        lifetime: Number(days) * DAY, total: Number(total) * MIB, perFile: Number(perFile) * MIB,
      }));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Sheet open onOpenChange={(open) => !open && !saving && onClose()}
      title={t("fileRequests.title")} closeLabel={t("common.close")}>
      {url && created ? (
        <div className={styles.form}>
          <p role="status">{t("fileRequests.ready", { folder: created.request.folder })}</p>
          <QrCode className={styles.qr} value={url} label={t("fileRequests.qr")} />
          <ShareResult url={url} note={t("fileRequests.onlyNow")} />
          <p className={styles.hint}>{reachability(window.location.hostname)}</p>
          <SheetFooter>
            <Button onClick={() => onFolder(created.request.folder)}>{t("fileRequests.open")}</Button>
            <Button variant="primary" onClick={onClose}>{t("files.share.done")}</Button>
          </SheetFooter>
        </div>
      ) : (
        <div className={styles.form}>
          <p>{t("fileRequests.hint")}</p>
          <div className={styles.field}>
            <span>{t("files.share.expires")}</span>
            <ChoiceField label={t("files.share.expires")} value={days} onChange={setDays}
              options={([1, 7, 30] as const).map((n) => ({ value: String(n), label: t(`files.share.expiry.${n}d`) }))} />
          </div>
          <div className={styles.limits}>
            <Select label={t("fileRequests.total")} value={total} options={choices([100, 1024, 5120, 10240])}
              onChange={(value) => { setTotal(value); setPerFile(String(Math.min(Number(value), Number(perFile)))); }} />
            <Select label={t("fileRequests.perFile")} value={perFile} onChange={setPerFile}
              options={choices([10, 50, 100, 500, 1024].filter((size) => size <= Number(total)))} />
          </div>
          <p className={styles.hint}>{t("fileRequests.limits")}</p>
          {error && <p role="alert" className={styles.error}>{error}</p>}
          <RequestList onFolder={onFolder} />
          <SheetFooter cancel={t("files.dialog.cancel")}>
            <Button variant="primary" disabled={saving} onClick={() => void create()}>{t("fileRequests.create")}</Button>
          </SheetFooter>
        </div>
      )}
    </Sheet>
  );
}
