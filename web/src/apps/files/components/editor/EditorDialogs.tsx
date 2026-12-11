import { Button, Dialog } from "@/design";
import { t } from "@/i18n";

export type UnsavedDialogProps = { name: string; onSave: () => void; onDiscard: () => void; onCancel: () => void };

/** "Save the changes to “name”?" when closing an edited file. */
export function UnsavedDialog({ name, onSave, onDiscard, onCancel }: UnsavedDialogProps) {
  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("files.editor.unsavedTitle", { name })}
      description={t("files.editor.unsavedHint")}
      actions={<>
        <Button onClick={onDiscard}>{t("files.editor.discard")}</Button>
        <Button onClick={onCancel}>{t("files.dialog.cancel")}</Button>
        <Button variant="primary" onClick={onSave}>{t("files.editor.save")}</Button>
      </>} />
  );
}

export type ConflictDialogProps = { name: string; onKeepMine: () => void; onReload: () => void; onCancel: () => void };

/** The file changed on the server after it was opened: keep this version or load that one. */
export function ConflictDialog({ name, onKeepMine, onReload, onCancel }: ConflictDialogProps) {
  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("files.editor.conflictTitle", { name })}
      description={t("files.editor.conflictHint")}
      actions={<>
        <Button onClick={onCancel}>{t("files.dialog.cancel")}</Button>
        <Button onClick={onReload}>{t("files.editor.reload")}</Button>
        <Button variant="primary" onClick={onKeepMine}>{t("files.editor.keepMine")}</Button>
      </>} />
  );
}
