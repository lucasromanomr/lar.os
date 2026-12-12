import { useState } from "react";
import { fileRequestsApi, type FileRequestDto } from "@/api/fileRequests";
import { Badge, Button, IconButton, ListGroup, ProgressBar, Spinner } from "@/design";
import { t } from "@/i18n";
import { RefreshCw } from "@/design/icons";
import { useListing } from "../hooks/useListing";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { countText, errorText } from "../lib/messages";
import { bytes, deadline } from "./options";
import styles from "./Requests.module.css";

export function RequestList({ onFolder }: { onFolder: (folder: string) => void }) {
  const { items: rows, reload, status } = useListing("file-requests", fileRequestsApi.list);
  const [error, setError] = useState("");
  const [confirm, setConfirm] = useState<FileRequestDto>();
  const revoke = async (id: number) => {
    try {
      await fileRequestsApi.revoke(id);
      reload();
    } catch (failure) {
      setError(errorText(failure));
    }
  };
  if (error || status === "error") {
    return <div role="alert">{error || t("files.loadFailed")} <Button onClick={() => { setError(""); reload(); }}>{t("common.retry")}</Button></div>;
  }
  if (!rows) return <Spinner label={t("common.loading")} />;
  if (rows.length === 0) return null;
  return (
    <section className={styles.field}>
      <div className={styles.line}>
        <h3>{t("fileRequests.manage")}</h3>
        <IconButton label={t("files.refresh")} size="sm" onClick={reload}><RefreshCw aria-hidden="true" /></IconButton>
      </div>
      <ListGroup>
        {rows.map((row) => (
          <li key={row.id} className={styles.row}>
            <div className={styles.line}>
              <strong>{row.folder}</strong>
              <Badge tone={row.active ? "success" : "neutral"} dot>
                {t(row.active ? "files.links.active" : "files.links.inactive")}
              </Badge>
            </div>
            <p className={styles.hint}>{t("fileRequests.deadline", { when: deadline(row.expiresAt) })}</p>
            <p className={styles.hint}>{countText(row.received)} · {bytes(row.used)} / {bytes(row.total)}</p>
            <ProgressBar label={row.folder} percent={(row.used / row.total) * 100} />
            <div className={styles.line}>
              <Button size="sm" onClick={() => onFolder(row.folder)}>{t("fileRequests.open")}</Button>
              <Button size="sm" variant="danger" onClick={() => setConfirm(row)}>{t("files.links.revoke")}</Button>
            </div>
          </li>
        ))}
      </ListGroup>
      {confirm && <ConfirmDialog title={t("fileRequests.revoke", { folder: confirm.folder })}
        description={t("fileRequests.keep")} confirmLabel={t("files.links.revoke")}
        onClose={() => setConfirm(undefined)} onConfirm={() => void revoke(confirm.id)} />}
    </section>
  );
}
