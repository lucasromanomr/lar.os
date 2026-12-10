import type { CSSProperties } from "react";
import { ChevronDown, ChevronUp } from "@/design/icons";
import { ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { dateText, kindText, sizeText } from "../lib/messages";
import { resultFolder } from "../lib/search";
import type { Sort, SortKey } from "../lib/sort";
import { FileIcon } from "./FileIcon";
import { ShareBadge } from "./ShareBadge";
import { TagDots } from "./TagDots";
import { SORT_KEYS } from "./folderMenus";
import { entryItems } from "./entryMenu";
import { pressProps, type EntriesViewProps } from "./entryPress";
import styles from "./FileList.module.css";

export type FileListProps = EntriesViewProps & {
  sort: Sort;
  onSort: (key: SortKey) => void;
  /** Search results: each row also names its folder, relative to this one. */
  searchBase?: string;
};

function Location({ path, base }: { path: string; base: string }) {
  const folder = resultFolder({ path }, base);
  return folder ? <span className={`${styles.location} truncate`}>{t("files.inFolder", { folder })}</span> : null;
}

/** List view with sortable columns. Narrow panels keep only the name, with details below it. */
export function FileList(props: FileListProps) {
  const { entries, selected, handlers, sort, onSort, searchBase } = props;
  const Arrow = sort.ascending ? ChevronUp : ChevronDown;
  return (
    <div className={styles.list} role="group" aria-label={t("files.view.list")}>
      <div className={styles.header}>
        {SORT_KEYS.map((key) => (
          <button key={key} type="button" className={styles.column} data-col={key} data-sorted={sort.key === key || undefined} onClick={() => onSort(key)}>
            {t(`files.sort.${key}`)}
            {sort.key === key && (
              <>
                <Arrow aria-hidden="true" />
                <span className="sr-only">{t(sort.ascending ? "files.sort.ascending" : "files.sort.descending")}</span>
              </>
            )}
          </button>
        ))}
      </div>
      <ul className={styles.rows}>
        {entries.map((entry, index) => (
          <li key={entry.path} className="enter-stagger" style={{ "--i": index } as CSSProperties}>
            <ContextMenuArea items={entryItems(entry, selected, handlers)}>
              <button type="button" className={styles.row} {...pressProps(entry, props)}>
                <span className={styles.name} data-col="name">
                  <FileIcon entry={entry} size={20} />
                  <span className={styles.text}>
                    <span className={styles.nameLine}>
                      <span className="truncate">{entry.name}</span>
                      <ShareBadge path={entry.path} placement="inline" />
                      <TagDots path={entry.path} />
                    </span>
                    {searchBase !== undefined && <Location path={entry.path} base={searchBase} />}
                    <span className={styles.details}>{`${dateText(entry.modified)} · ${sizeText(entry)}`}</span>
                  </span>
                </span>
                <span data-col="modified">{dateText(entry.modified)}</span>
                <span data-col="size">{sizeText(entry)}</span>
                <span data-col="type">{kindText(entry)}</span>
              </button>
            </ContextMenuArea>
          </li>
        ))}
      </ul>
    </div>
  );
}
