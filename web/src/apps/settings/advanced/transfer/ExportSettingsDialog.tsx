import { type FormEvent, useState } from "react";
import { apiErrorText } from "@/api/errorKey";
import { settingsTransferApi } from "@/api/settingsTransfer";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import { saveFile, settingsFileName } from "./transferFile";

/** Asks for the file's password twice, then saves the sealed settings file. */
export function ExportSettingsDialog({ onClose }: { onClose: () => void }) {
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (password !== repeat) return setError(t("settings.advanced.transfer.mismatch"));
    setBusy(true);
    setError(null);
    try {
      const { file } = await settingsTransferApi.export(password);
      saveFile(file, settingsFileName(new Date()));
      onClose();
    } catch (cause) {
      setError(apiErrorText(cause, {}, "settings.advanced.transfer.failed"));
      setBusy(false);
    }
  };

  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onClose()} title={t("settings.advanced.transfer.exportTitle")}
      description={t("settings.advanced.transfer.exportBody")}
      actions={<>
        <Button variant="plain" disabled={busy} onClick={onClose}>{t("settings.cancel")}</Button>
        <Button variant="primary" type="submit" form="settings-export-form" disabled={busy || password === ""}>
          {t("settings.advanced.transfer.save")}
        </Button>
      </>}>
      <form id="settings-export-form" onSubmit={(event) => void submit(event)}>
        <TextField label={t("settings.advanced.transfer.password")} type="password" autoComplete="new-password"
          value={password} onChange={(event) => setPassword(event.target.value)} autoFocus />
        <TextField label={t("settings.advanced.transfer.repeat")} type="password" autoComplete="new-password"
          value={repeat} onChange={(event) => setRepeat(event.target.value)} error={error ?? undefined} />
      </form>
    </Dialog>
  );
}
