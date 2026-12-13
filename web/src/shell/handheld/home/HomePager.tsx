import { type CSSProperties, type PointerEvent, type ReactNode, type RefObject, useEffect, useImperativeHandle, useRef, useState } from "react";
import { cx, useIconScale } from "@/design";
import { t } from "@/i18n";
import type { Pin, Pins } from "./homeLayout";
import { gridFor, minRowHeight, pageCount, paginate } from "./pages";
import type { GridControl } from "./useGridDrag";
import { useBoxSize } from "./useBoxSize";
import edit from "./HomeEdit.module.css";
import styles from "./HomePager.module.css";

/** Space between cells, both ways. */
const GAP = 12;
const PHONE_GAP = 8;
/** Wider than any grid: takes the whole row. */
export const FULL = 99;

export type PagerItem = {
  id: string;
  w: number;
  h: number;
  /** A page break placed by hand: this item starts a page. */
  newPage?: boolean;
  node: ReactNode;
  /** While editing, a press starts dragging the item to any free cell. */
  drag?: { begin: (event: PointerEvent<HTMLElement>) => void; lifted: boolean };
};

type Props = {
  items: readonly PagerItem[];
  editing: boolean;
  /** Cells picked by hand. */
  pins: Pins;
  /** Where the held item would land: outlined. */
  target: (Pin & { w: number; h: number }) | null;
  onBackground: () => void;
  label: string;
  controlRef?: RefObject<GridControl | null>;
};

function PageButtons({ total, current, label, go }: { total: number; current: number; label: string; go: (page: number) => void }) {
  return (
    <div className={styles.dots} role="group" aria-label={label}>
      {Array.from({ length: total }, (_, page) => (
        <button
          key={page}
          type="button"
          aria-current={page === current || undefined}
          aria-label={t("home.page", { n: page + 1, total })}
          className={styles.dot}
          onClick={() => go(page)}
        />
      ))}
    </div>
  );
}

/**
 * The home screen between the header and the Dock: a grid sized to the screen, split into
 * pages that swipe sideways and snap, with page dots under them. While editing there is one
 * spare empty page at the end, so an item can be dropped on a page of its own.
 */
export function HomePager({ items, editing, pins, target, onBackground, label, controlRef }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const { width, height } = useBoxSize(scroller);
  const [current, setCurrent] = useState(0);
  const scale = useIconScale();
  const compact = width > 0 && width <= 640;
  const gap = compact ? PHONE_GAP : GAP;
  const { cols, rows } = gridFor(width, height, gap, scale, compact);
  const rowMin = minRowHeight(scale, compact);
  const scrollsVertically = height < 2 * rowMin + gap;
  const spots = width > 0 ? paginate(items, cols, rows, pins) : [];
  const used = pageCount(spots);
  const total = editing ? used + 1 : used;
  const byId = new Map(items.map((item) => [item.id, item]));
  const grid = {
    "--cols": cols, "--rows": rows, "--row-min": `${rowMin}px`,
    "--row-max": compact ? `${rowMin}px` : "1fr", "--gap": `${gap}px`,
  } as CSSProperties;
  const go = (page: number) => scroller.current?.scrollTo({ left: page * (scroller.current?.clientWidth ?? 0) });
  const pageNow = () => Math.round((scroller.current?.scrollLeft ?? 0) / Math.max(1, scroller.current?.clientWidth ?? 1));
  useImperativeHandle(controlRef, () => ({
    flip: (direction) => {
      const next = pageNow() + direction;
      if (next < 0 || next >= total) return false;
      go(next);
      return true;
    },
    cellAt: (x, y, w, h) => {
      const page = pageNow();
      const el = scroller.current?.children[page];
      if (!el) return null;
      const box = el.getBoundingClientRect();
      const style = getComputedStyle(el);
      const left = box.left + parseFloat(style.paddingLeft);
      const inner = box.width - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
      const colStep = (inner + gap) / cols;
      const rowStep = compact ? rowMin + gap : Math.max(rowMin + gap, (el.clientHeight + gap) / rows);
      const clamp = (n: number, max: number) => Math.max(0, Math.min(max, Math.round(n)));
      return { page, col: clamp((x - left) / colStep, cols - Math.min(w, cols)), row: clamp((y - box.top + el.scrollTop) / rowStep, rows - Math.min(h, rows)) };
    },
    spots: () => spots,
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
        data-compact-widgets={compact || undefined}
        data-sorting={target ? "" : undefined}
        aria-label={label}
        role="region"
        onScroll={(e) => setCurrent(Math.round(e.currentTarget.scrollLeft / Math.max(1, e.currentTarget.clientWidth)))}
      >
        {Array.from({ length: total }, (_, page) => (
          // oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/no-noninteractive-tabindex -- the current short page can be scrolled by keyboard; Escape and Done end editing
          <div key={page} className={styles.page} style={grid} role="group" data-home-page="" tabIndex={scrollsVertically && current === page ? 0 : undefined} aria-label={t("home.page", { n: page + 1, total })} onClick={(e) => e.target === e.currentTarget && onBackground()}>
            {target?.page === page && (
              <div className={cx(edit.target, "sq")} style={{ gridColumn: `${target.col + 1} / span ${target.w}`, gridRow: `${target.row + 1} / span ${target.h}` }} aria-hidden="true" />
            )}
            {spots
              .filter((spot) => spot.page === page)
              .map((spot) => {
                const item = byId.get(spot.id);
                if (!item) return null;
                const drag = editing ? item.drag : undefined;
                return (
                  <div
                    key={spot.id}
                    className={cx(styles.cell, editing && edit.wiggle, editing && spot.w === 1 && edit.icon, drag?.lifted && edit.lifted)}
                    style={{ gridColumn: `${spot.col + 1} / span ${spot.w}`, gridRow: `${spot.row + 1} / span ${spot.h}` }}
                    data-home-item={spot.id}
                    onPointerDown={drag?.begin}
                  >
                    {item.node}
                  </div>
                );
              })}
          </div>
        ))}
      </div>
      {total > 1 && <PageButtons total={total} current={current} label={label} go={go} />}
    </>
  );
}
