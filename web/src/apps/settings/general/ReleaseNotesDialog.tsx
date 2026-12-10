import type { LatestReleaseDto } from "@/api/generated/LatestReleaseDto";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import styles from "./General.module.css";
import { parseNotes } from "./releaseNotes";

export type ReleaseNotesDialogProps = {
  release: LatestReleaseDto;
  open: boolean;
  onOpenChange: (open: boolean) => void;
};

/** "What's new": the release notes as plain headings, list items and paragraphs. */
export function ReleaseNotesDialog({ release, open, onOpenChange }: ReleaseNotesDialogProps) {
  const blocks = parseNotes(release.notes);
  const actions = (
    <>
      <Button variant="plain" onClick={() => window.open(release.notesUrl, "_blank", "noopener,noreferrer")}>
        {t("settings.update.openRelease")}
      </Button>
      <Button variant="primary" onClick={() => onOpenChange(false)}>{t("settings.update.close")}</Button>
    </>
  );
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={t("settings.update.whatsNewTitle", { version: release.version })} actions={actions}>
      <div className={styles.notes}>
        {blocks.length === 0 && <p>{t("settings.update.noNotes")}</p>}
        {blocks.map((block) =>
          block.kind === "heading" ? <h4 key={block.id}>{block.text}</h4>
            : block.kind === "item" ? <p key={block.id} className={styles.noteItem}>{block.text}</p>
              : <p key={block.id}>{block.text}</p>,
        )}
      </div>
    </Dialog>
  );
}
