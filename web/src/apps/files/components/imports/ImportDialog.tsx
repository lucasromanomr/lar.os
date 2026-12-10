import { useState } from "react";
import { ApiError } from "@/api/client";
import type { NewImport } from "@/api/imports";
import { Button, Dialog } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { errorText } from "../../lib/messages";
import { DEFAULT_IMPORT, toImportRequest } from "../../lib/imports";
import { ImportForm } from "./ImportForm";
import styles from "./Imports.module.css";

export type ImportDialogProps = {
  source: string;
  /** Shown in the title: the volume or folder's display name. */
  sourceName: string;
  onStart: (request: NewImport) => Promise<void>;
  onClose: () => void;
};

const ERRORS: Partial<Record<string, MessageKey>> = {
  invalid: "files.import.error.invalid",
  not_found: "files.import.error.missing",
  conflict: "files.import.error.busy",
};

function startError(error: unknown): string {
  const key = error instanceof ApiError ? ERRORS[error.code] : undefined;
  return key ? t(key) : errorText(error);
}

/** "Import…": where to, copy or move, which files and how to sort them. Progress shows in the panel. */
export function ImportDialog({ source, sourceName, onStart, onClose }: ImportDialogProps) {
  const [options, setOptions] = useState(DEFAULT_IMPORT);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const start = async () => {
    setBusy(true);
    setError(null);
    try {
      await onStart(toImportRequest(source, options));
      onClose();
    } catch (e) {
      setError(startError(e));
      setBusy(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("files.import.title", { name: sourceName })}
      description={t("files.import.hint")}
      actions={
        <>
          <Button onClick={onClose}>{t("files.dialog.cancel")}</Button>
          <Button variant="primary" disabled={busy} onClick={() => void start()}>{t("files.import.start")}</Button>
        </>
      }
    >
      <ImportForm options={options} onChange={setOptions} />
      {error && <p className={styles.error} role="alert">{error}</p>}
    </Dialog>
  );
}
