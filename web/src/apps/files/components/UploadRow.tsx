import { X } from "@/design/icons";
import { Button, IconButton, ProgressBar } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, usagePercent } from "@/lib/format";
import { isFinished, type UploadTask } from "../lib/uploads";
import { FileIcon } from "./FileIcon";
import styles from "./UploadPanel.module.css";

export type UploadRowProps = {
  task: UploadTask;
  onCancel: (id: number) => void;
  onResolve: (id: number, overwrite: boolean) => void;
};

function statusText(task: UploadTask): string {
  switch (task.status) {
    case "uploading":
      if (task.retrying) return t("files.uploads.retrying");
      return `${formatBytes(task.sentBytes, locale)} / ${formatBytes(task.file.size, locale)}`;
    case "conflict":
      return t("files.uploads.conflict");
    default:
      return t(`files.uploads.${task.status}`);
  }
}

/** One upload: name, progress or status, and cancel / replace-or-skip buttons. */
export function UploadRow({ task, onCancel, onResolve }: UploadRowProps) {
  const entry = { name: task.file.name, path: task.file.name, kind: "file" as const, sizeBytes: task.file.size, modified: "" };
  return (
    <li className={`${styles.row} enter`} data-status={task.status}>
      <FileIcon entry={entry} size={28} />
      <div className={styles.body}>
        <p className={`${styles.name} truncate`}>{task.file.name}</p>
        {task.status === "uploading" ? (
          <ProgressBar kind="accent" label={task.file.name} percent={usagePercent(task.sentBytes, task.file.size)} />
        ) : null}
        <p className={styles.status}>{statusText(task)}</p>
        {task.status === "conflict" && (
          <div className={styles.choices}>
            <Button size="sm" onClick={() => onResolve(task.id, false)}>{t("files.uploads.skip")}</Button>
            <Button size="sm" variant="primary" onClick={() => onResolve(task.id, true)}>{t("files.uploads.replace")}</Button>
          </div>
        )}
      </div>
      {!isFinished(task) && task.status !== "conflict" && (
        <IconButton label={t("files.uploads.cancel")} size="sm" variant="ghost" onClick={() => onCancel(task.id)}>
          <X aria-hidden="true" />
        </IconButton>
      )}
    </li>
  );
}

