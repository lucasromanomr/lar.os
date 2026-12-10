import { Spinner, dropTargetProps } from "@/design";
import { t } from "@/i18n";
import type { FileEntry } from "@/api/files";
import { useColumnEntries } from "../../hooks/useColumnEntries";
import type { DropInto } from "../../hooks/useDropInto";
import type { Sort } from "../../lib/sort";
import { ColumnRow } from "./ColumnRow";
import styles from "./Columns.module.css";

export type ParentColumnProps = {
  dir: string;
  /** The child leading to the open folder. */
  child: string;
  sort: Sort;
  /** A folder opens it; a file opens this column's folder. */
  onOpenDir: (path: string) => void;
  drop?: DropInto;
};

/** A folder above the open one, with the way down highlighted. */
export function ParentColumn({ dir, child, sort, onOpenDir, drop }: ParentColumnProps) {
  const entries = useColumnEntries(dir, sort);
  const open = (entry: FileEntry) => onOpenDir(entry.kind === "dir" ? entry.path : dir);
  return (
    <ul className={styles.column} aria-label={dir || t("files.home")}>
      {!entries && <li className={styles.center}><Spinner label={t("common.loading")} /></li>}
      {entries?.map((entry) => (
        <li key={entry.path}>
          <ColumnRow
            entry={entry}
            onPath={entry.path === child}
            aria-current={entry.path === child ? "location" : undefined}
            onClick={(event) => {
              event.stopPropagation();
              open(entry);
            }}
            {...dropTargetProps(entry.kind === "dir" ? drop?.folder(entry.path) : undefined)}
          />
        </li>
      ))}
    </ul>
  );
}
