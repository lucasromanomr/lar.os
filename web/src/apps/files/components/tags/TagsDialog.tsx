import { Check, Minus } from "@/design/icons";
import { Button, Dialog } from "@/design";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { saveTags, tagsOf, useTags } from "../../hooks/useTags";
import { TAG_COLORS, TAG_TONE, tagState, toggleTag, type TagColor } from "../../lib/tags";
import styles from "./TagsDialog.module.css";

export type TagsDialogProps = { entries: FileEntry[]; onClose: () => void; onError: (text: string) => void };

/**
 * Tags for one item or a selection: a row of colour buttons that switch at once. For a selection,
 * a colour only some items have shows a dash; pressing it gives it to all of them.
 */
export function TagsDialog({ entries, onClose, onError }: TagsDialogProps) {
  // Subscribes to tag changes so the buttons follow saves (and rollbacks).
  useTags(entries[0]?.path ?? "");
  const groups = entries.map((e) => tagsOf(e.path));
  const flip = (color: TagColor) => {
    const giveAll = tagState(groups, color) !== "on";
    for (const entry of entries) {
      const current = tagsOf(entry.path);
      if (current.includes(color) === giveAll) continue;
      saveTags(entry.path, toggleTag(current, color)).catch(() => onError(t("files.tags.failed")));
    }
  };
  const title = entries.length === 1 ? t("files.tags.titleOne", { name: entries[0]?.name ?? "" }) : t("files.tags.titleMany", { n: entries.length });
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={title} actions={<Button variant="primary" onClick={onClose}>{t("files.share.done")}</Button>}>
      <div className={styles.colors} role="group" aria-label={t("files.tags.menu")}>
        {TAG_COLORS.map((color) => {
          const state = tagState(groups, color);
          return (
            <button key={color} type="button" className={styles.color} data-tone={TAG_TONE[color]} aria-pressed={state === "mixed" ? "mixed" : state === "on"}
              aria-label={t(`files.tags.${color}`)} title={t(`files.tags.${color}`)} onClick={() => flip(color)}>
              {state === "on" && <Check aria-hidden="true" />}
              {state === "mixed" && <Minus aria-hidden="true" />}
            </button>
          );
        })}
      </div>
    </Dialog>
  );
}
