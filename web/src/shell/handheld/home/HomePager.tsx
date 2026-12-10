import { type CSSProperties, type PointerEvent, type ReactNode, type RefObject, useEffect, useImperativeHandle, useRef, useState } from "react";
import { cx } from "@/design";
import { t } from "@/i18n";
import { gridFor, pageCount, paginate } from "./pages";
import { useBoxSize } from "./useBoxSize";
import edit from "./HomeEdit.module.css";
import styles from "./HomePager.module.css";

/** Space between cells, both ways. */
const GAP = 12;
/** Wider than any grid: takes the whole row. */
export const FULL = 99;

/** What a drag needs from the pager: turn the page, and tell whether it is on the spare page. */
export type PagerControl = { flip: (direction: -1 | 1) => boolean; onSparePage: () => boolean };

export type PagerItem = {
  id: string;
  w: number;
  h: number;
  /** A page break placed by hand: this item starts a page. */
  newPage?: boolean;
  node: ReactNode;
  /** Items of one group drag to reorder among themselves while editing. */
  sort?: { group: string; index: number; begin: (index: number) => (event: PointerEvent<HTMLElement>) => void; lifted: boolean };
};

type Props = {
  items: readonly PagerItem[];
  editing: boolean;
  /** An item is being dragged: the others animate as they step aside. */
  sorting: boolean;
  onBackground: () => void;
  label: string;
  controlRef?: RefObject<PagerControl | null>;
};

/**
 * The home screen between the header and the Dock: a grid sized to the screen, split into
 * pages that swipe sideways and snap, with page dots under them. While editing there is one
 * spare empty page at the end: an app dropped there starts a page of its own.
 */
export function HomePager({ items, editing, sorting, onBackground, label, controlRef }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const { width, height } = useBoxSize(scroller);
  const [current, setCurrent] = useState(0);
  const { cols, rows } = gridFor(width, height, GAP);
  const spots = width > 0 ? paginate(items, cols, rows) : [];
  const used = pageCount(spots);
  const total = editing ? used + 1 : used;
  const byId = new Map(items.map((item) => [item.id, item]));
  const grid = { "--cols": cols, "--rows": rows, "--gap": `${GAP}px` } as CSSProperties;
  const go = (page: number) => scroller.current?.scrollTo({ left: page * (scroller.current?.clientWidth ?? 0), behavior: "smooth" });
  const pageNow = () => Math.round((scroller.current?.scrollLeft ?? 0) / Math.max(1, scroller.current?.clientWidth ?? 1));
  useImperativeHandle(controlRef, () => ({
    flip: (direction) => {
      const next = pageNow() + direction;
      if (next < 0 || next >= total) return false;
      go(next);
      return true;
    },
    onSparePage: () => editing && pageNow() === used,
  }));
  // Leaving edit mode drops the spare page; don't stay scrolled onto it.
  useEffect(() => {
    if (current >= total) go(total - 1);
  });

  return (
    <>
      <div
        ref={scroller}
        className={styles.scroller}
        data-sort-root=""
        data-sorting={sorting || undefined}
        aria-label={label}
        role="region"
        onScroll={(e) => setCurrent(Math.round(e.currentTarget.scrollLeft / Math.max(1, e.currentTarget.clientWidth)))}
      >
        {Array.from({ length: total }, (_, page) => (
          // oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions -- a tap on empty space ends editing; Escape and Done do it from the keyboard
          <div key={page} className={styles.page} style={grid} role="group" aria-label={t("home.page", { n: page + 1, total })} onClick={(e) => e.target === e.currentTarget && onBackground()}>
            {spots
              .filter((spot) => spot.page === page)
              .map((spot) => {
                const item = byId.get(spot.id);
                if (!item) return null;
                const sortable = editing && item.sort;
                return (
                  <div
                    key={spot.id}
                    className={cx(styles.cell, editing && edit.wiggle, editing && spot.w === 1 && edit.icon, item.sort?.lifted && edit.lifted)}
                    style={{ gridColumn: `${spot.col + 1} / span ${spot.w}`, gridRow: `${spot.row + 1} / span ${spot.h}` }}
                    data-sort-group={item.sort?.group}
                    data-sort-index={item.sort?.index}
                    onPointerDown={sortable && item.sort ? item.sort.begin(item.sort.index) : undefined}
                  >
                    {item.node}
                  </div>
                );
              })}
          </div>
        ))}
      </div>
      {total > 1 && (
        <div className={styles.dots} role="tablist" aria-label={label}>
          {Array.from({ length: total }, (_, page) => (
            <button
              key={page}
              type="button"
              role="tab"
              aria-selected={page === current}
              aria-label={t("home.page", { n: page + 1, total })}
              className={styles.dot}
              onClick={() => go(page)}
            />
          ))}
        </div>
      )}
    </>
  );
}
