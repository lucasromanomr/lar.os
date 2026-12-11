import { NotebookPen } from "@/design/icons";
import { t } from "@/i18n";
import { Widget } from "./Widget";
import styles from "./Note.module.css";

/** A short note kept on this device; written in the widget's settings. */
export function NoteWidget({ note }: { note: string | undefined }) {
  return (
    <Widget icon={NotebookPen} tone="yellow" title={t("widgets.note")}>
      {note ? <p className={styles.note}>{note}</p> : <p className={styles.noteEmpty}>{t("widgets.note.empty")}</p>}
    </Widget>
  );
}
