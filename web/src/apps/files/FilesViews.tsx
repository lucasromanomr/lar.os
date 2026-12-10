import { ChevronDown, ChevronRight, ChevronUp } from "lucide-react";
import { type DragEvent, type MouseEvent, useEffect, useRef } from "react";
import { t } from "../../i18n";
import { FileIcon } from "./FileIcon";
import type { Sort, SortKey } from "./model";
import { type Row, formatModified, formatSize, kindLabel } from "./rows";

export type ItemProps = {
  selected: boolean;
  renaming: boolean;
  dropping: boolean;
  onPointerDown: (e: MouseEvent) => void;
  onContextMenu: (e: MouseEvent) => void;
  onDoubleClick: () => void;
  onRename: (name: string | null) => void;
  draggable: boolean;
  onDragStart: (e: DragEvent) => void;
  drop?: {
    onDragOver: (e: DragEvent) => void;
    onDragLeave: (e: DragEvent) => void;
    onDrop: (e: DragEvent) => void;
  };
};

type ViewProps = {
  rows: Row[];
  itemProps: (row: Row, index: number) => ItemProps;
  /** The window is focused: selection uses the accent colour, otherwise grey. */
  focused: boolean;
  sort: Sort;
  onSort: (sort: Sort) => void;
};

/** In-place name editor: selects the name without its extension, Enter saves, Esc cancels. */
function RenameField({ name, onDone }: { name: string; onDone: (name: string | null) => void }) {
  const ref = useRef<HTMLInputElement>(null);
  const done = useRef(false);
  useEffect(() => {
    const input = ref.current;
    if (!input) return;
    input.focus();
    const dot = name.lastIndexOf(".");
    input.setSelectionRange(0, dot > 0 ? dot : name.length);
  }, [name]);
  const finish = (value: string | null) => {
    if (done.current) return;
    done.current = true;
    onDone(value);
  };
  return (
    <input
      ref={ref}
      className="rename-field"
      defaultValue={name}
      aria-label={t("files.rename")}
      onPointerDown={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") finish(e.currentTarget.value);
        if (e.key === "Escape") finish(null);
      }}
      onBlur={(e) => finish(e.currentTarget.value)}
    />
  );
}

function rowAttrs(row: Row, p: ItemProps) {
  return {
    "data-row": row.key,
    "aria-selected": p.selected,
    draggable: p.draggable,
    onPointerDown: p.onPointerDown,
    onContextMenu: p.onContextMenu,
    onDoubleClick: p.onDoubleClick,
    onDragStart: p.onDragStart,
    ...p.drop,
  };
}

export function IconGrid({ rows, itemProps, focused }: ViewProps) {
  return (
    <ul className={`files-grid${focused ? "" : " is-inactive"}`} role="listbox" aria-multiselectable="true">
      {rows.map((row, i) => {
        const p = itemProps(row, i);
        return (
          <li
            key={row.key}
            role="option"
            className={`grid-item${p.selected ? " is-selected" : ""}${p.dropping ? " is-drop" : ""}`}
            title={row.originalPath ?? row.name}
            {...rowAttrs(row, p)}
          >
            <span className="grid-icon sq">
              <FileIcon kind={row.kind} name={row.name} />
            </span>
            {p.renaming ? (
              <RenameField name={row.name} onDone={p.onRename} />
            ) : (
              <span className="grid-name sq">{row.name}</span>
            )}
          </li>
        );
      })}
    </ul>
  );
}

const COLUMNS: { key: SortKey; label: "files.col.name" | "files.col.modified" | "files.col.size" | "files.col.kind"; className: string }[] = [
  { key: "name", label: "files.col.name", className: "col-name" },
  { key: "modified", label: "files.col.modified", className: "col-date" },
  { key: "size", label: "files.col.size", className: "col-size" },
  { key: "kind", label: "files.col.kind", className: "col-kind" },
];

export function ListTable({ rows, itemProps, focused, sort, onSort }: ViewProps) {
  return (
    <table className={`files-table${focused ? "" : " is-inactive"}`} aria-multiselectable="true" role="grid">
      <thead>
        <tr>
          {COLUMNS.map((c) => {
            const active = sort.key === c.key;
            return (
              <th
                key={c.key}
                scope="col"
                className={`${c.className}${active ? " is-sorted" : ""}`}
                aria-sort={active ? (sort.descending ? "descending" : "ascending") : "none"}
              >
                <button type="button" onClick={() => onSort({ key: c.key, descending: active ? !sort.descending : c.key !== "name" })}>
                  {t(c.label)}
                  {active && (sort.descending ? <ChevronDown aria-hidden="true" /> : <ChevronUp aria-hidden="true" />)}
                </button>
              </th>
            );
          })}
        </tr>
      </thead>
      <tbody>
        {rows.map((row, i) => {
          const p = itemProps(row, i);
          return (
            <tr key={row.key} className={`${p.selected ? "is-selected" : ""}${p.dropping ? " is-drop" : ""}`} {...rowAttrs(row, p)}>
              <td className="col-name">
                <span className="cell-name">
                  <FileIcon kind={row.kind} name={row.name} size={18} />
                  {p.renaming ? <RenameField name={row.name} onDone={p.onRename} /> : <span className="cell-text">{row.name}</span>}
                </span>
              </td>
              <td className="col-date">{formatModified(row.modified)}</td>
              <td className="col-size num">{formatSize(row)}</td>
              <td className="col-kind">{kindLabel(row.kind)}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** iOS-style rows for phones and tablets. */
export function CompactList({ rows, itemProps }: ViewProps) {
  return (
    <ul className="compact-list sq" role="listbox">
      {rows.map((row, i) => {
        const p = itemProps(row, i);
        return (
          <li
            key={row.key}
            role="option"
            className={`compact-row${p.selected ? " is-selected" : ""}`}
            {...rowAttrs(row, p)}
            onClick={p.onDoubleClick}
          >
            <FileIcon kind={row.kind} name={row.name} size={40} />
            <span className="compact-text">
              {p.renaming ? <RenameField name={row.name} onDone={p.onRename} /> : <span className="compact-name">{row.name}</span>}
              <span className="compact-meta">
                {formatModified(row.modified)}
                {!row.isDir && ` · ${formatSize(row)}`}
              </span>
            </span>
            {row.isDir && <ChevronRight aria-hidden="true" className="chevron" />}
          </li>
        );
      })}
    </ul>
  );
}
