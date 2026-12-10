import { Button, Dialog } from "@/design";
import { t } from "@/i18n";

export type ConfirmDialogProps = {
  title: string;
  confirmLabel: string;
  onConfirm: () => void;
  onClose: () => void;
  /** Defaults to "This cannot be undone." */
  description?: string;
};

/** "Are you sure?" for actions that cannot be undone; the destructive button is red. */
export function ConfirmDialog({ title, confirmLabel, onConfirm, onClose, description }: ConfirmDialogProps) {
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={title}
      description={description ?? t("files.trash.cannotUndo")}
      actions={
        <>
          <Button onClick={onClose}>{t("files.dialog.cancel")}</Button>
          <Button variant="danger" onClick={() => (onConfirm(), onClose())}>
            {confirmLabel}
          </Button>
        </>
      }
    />
  );
}
