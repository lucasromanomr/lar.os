import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { ConfirmDialog } from "./ConfirmDialog";

export type TrashConfirmProps = { entries: readonly FileEntry[]; confirm: () => void; cancel: () => void };

/** "Move to Trash?" asked when Settings > Files turns the confirmation on. */
export function TrashConfirm({ entries, confirm, cancel }: TrashConfirmProps) {
  const [first] = entries;
  const title = entries.length === 1 && first ? t("files.prefs.trashOne", { name: first.name }) : t("files.prefs.trashMany", { n: entries.length });
  return (
    <ConfirmDialog title={title} description={t("files.prefs.trashHint")} confirmLabel={t("files.moveToTrash")} onConfirm={confirm} onClose={cancel} />
  );
}
