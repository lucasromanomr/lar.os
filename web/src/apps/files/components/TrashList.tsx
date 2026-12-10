import { RotateCcw, Trash2 } from "lucide-react";
import type { CSSProperties } from "react";
import { ContextMenuArea, type MenuItem } from "@/design";
import type { TrashItem } from "@/api/files";
import { t } from "@/i18n";
import { dateText, sizeText } from "../lib/messages";
import { parentPath } from "../lib/path";
import { FileIcon } from "./FileIcon";
import type { Trash } from "../hooks/useTrash";
import styles from "./FileList.module.css";

// Name, original location, date deleted, size.
const TRASH_COLUMNS = { "--cols": "minmax(0, 1fr) 160px 170px 80px" } as CSSProperties;

function items(item: TrashItem, trash: Trash): MenuItem[] {
  return [
    { label: t("files.trash.restore"), icon: <RotateCcw aria-hidden="true" />, onSelect: () => trash.restore(item) },
    { kind: "separator" },
    { label: t("files.trash.deleteNow"), icon: <Trash2 aria-hidden="true" />, danger: true, onSelect: () => trash.setConfirm({ mode: "one", item }) },
  ];
}

/** Trashed items with where they came from; their menu puts them back or deletes them. */
export function TrashList({ entries, trash }: { entries: TrashItem[]; trash: Trash }) {
  const headers = [t("files.sort.name"), t("files.trash.from"), t("files.trash.trashedAt"), t("files.sort.size")];
  return (
    <div className={styles.list} style={TRASH_COLUMNS} role="group" aria-label={t("files.trash")}>
      <div className={styles.header}>
        {headers.map((label) => (
          <span key={label} className={styles.column}>{label}</span>
        ))}
      </div>
      <ul className={styles.rows}>
        {entries.map((item) => {
          const entry = { name: item.name, path: item.originalPath, kind: item.kind, sizeBytes: item.sizeBytes, modified: item.trashedAt };
          const from = parentPath(item.originalPath) || t("files.home");
          return (
            <li key={item.id}>
              <ContextMenuArea items={items(item, trash)}>
                <button type="button" className={styles.row} onDoubleClick={() => trash.restore(item)}>
                  <span className={styles.name} data-col="name">
                    <FileIcon entry={entry} size={20} />
                    <span className={styles.text}>
                      <span className="truncate">{item.name}</span>
                      <span className={styles.details}>{`${from} · ${dateText(item.trashedAt)}`}</span>
                    </span>
                  </span>
                  <span data-col="modified">{from}</span>
                  <span data-col="size">{dateText(item.trashedAt)}</span>
                  <span data-col="type">{sizeText(entry)}</span>
                </button>
              </ContextMenuArea>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
