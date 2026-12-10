import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { useFilesPrefs } from "../../hooks/useFilesPrefs";
import { dateText, kindText, sizeText } from "../../lib/messages";
import { FileIcon } from "../FileIcon";
import { TagDots } from "../TagDots";
import styles from "./Columns.module.css";

/** Last column when one file is selected: a large icon or thumbnail and its details. */
export function PreviewColumn({ entry }: { entry: FileEntry }) {
  const { thumbnails } = useFilesPrefs();
  const rows: Array<[string, string]> = [
    [t("files.sort.type"), kindText(entry)],
    [t("files.sort.size"), sizeText(entry)],
    [t("files.sort.modified"), dateText(entry.modified)],
  ];
  return (
    <aside key={entry.path} className={`${styles.preview} enter`} aria-label={entry.name}>
      <FileIcon entry={entry} size={128} thumbnail={thumbnails} />
      <p className={styles.previewName}>
        {entry.name}
        <TagDots path={entry.path} />
      </p>
      <dl className={styles.facts}>
        {rows.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </aside>
  );
}
