import { useLayoutEffect, useRef, type MouseEvent } from "react";
import { ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import type { FileEntry } from "@/api/files";
import { parentColumns } from "../../lib/columns";
import type { Sort } from "../../lib/sort";
import { entryItems } from "../entryMenu";
import { pressProps, type EntriesViewProps } from "../entryPress";
import { ColumnRow } from "./ColumnRow";
import { ParentColumn } from "./ParentColumn";
import { PreviewColumn } from "./PreviewColumn";
import styles from "./Columns.module.css";

export type ColumnViewProps = EntriesViewProps & {
  /** The open folder: the last column before the preview. */
  path: string;
  sort: Sort;
  onOpenDir: (path: string) => void;
};

/**
 * Finder's column view: the folders above the open one, the open folder, and a preview of the
 * selected file. A single click on a folder opens it in the next column.
 */
export function ColumnView(props: ColumnViewProps) {
  const { path, sort, entries, selected, handlers, onOpenDir, drop } = props;
  const strip = useRef<HTMLDivElement>(null);
  const only = selected.length === 1 ? selected[0] : undefined;
  const preview = only && only.kind !== "dir" ? only : undefined;
  // Each new column scrolls into view, like Finder sliding to the right.
  const end = preview?.path ?? path;
  useLayoutEffect(() => {
    const el = strip.current;
    if (!el || el.dataset.end === end) return;
    el.dataset.end = end;
    el.scrollTo({ left: el.scrollWidth, behavior: "smooth" });
  }, [end]);

  const click = (entry: FileEntry, base: (event: MouseEvent) => void) => (event: MouseEvent) => {
    if (entry.kind === "dir" && !(event.metaKey || event.ctrlKey || event.shiftKey)) {
      event.stopPropagation();
      handlers.onOpen(entry);
    } else base(event);
  };
  return (
    <div ref={strip} className={styles.strip} role="group" aria-label={t("files.view.columns")}>
      {parentColumns(path).map((column) => (
        <ParentColumn key={column.dir} {...column} sort={sort} onOpenDir={onOpenDir} drop={drop} />
      ))}
      <ul className={styles.column} aria-label={path || t("files.home")}>
        {entries.map((entry) => {
          const press = pressProps(entry, props);
          return (
            <li key={entry.path}>
              <ContextMenuArea items={entryItems(entry, selected, handlers)}>
                <ColumnRow entry={entry} {...press} onClick={click(entry, press.onClick)} />
              </ContextMenuArea>
            </li>
          );
        })}
      </ul>
      {preview && <PreviewColumn entry={preview} />}
    </div>
  );
}
