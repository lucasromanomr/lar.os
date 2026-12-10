import { cx, useMediaQuery } from "@/design";
import type { Bounds } from "../wm/geometry";
import { type BarCell, LAYOUTS, TOUCH_SCALE, barGeometry } from "../wm/snapBar";
import styles from "./SnapBar.module.css";

type Props = { bounds: Bounds; visible: boolean; active: BarCell | null };

/** Strip of layout pictures at the top of the screen while a window is dragged there. */
export function SnapBar({ bounds, visible, active }: Props) {
  const touch = useMediaQuery("(pointer: coarse)");
  const { bar, pictures, cells } = barGeometry(bounds, touch ? TOUCH_SCALE : 1);
  const place = (r: { x: number; y: number; w: number; h: number }, origin = { x: 0, y: 0 }) => ({
    left: r.x - origin.x,
    top: r.y - origin.y,
    width: r.w,
    height: r.h,
  });
  return (
    <div
      className={cx(styles.bar, "sq")}
      style={place(bar)}
      data-visible={visible || undefined}
      aria-hidden="true"
    >
      {pictures.map((picture, layout) => (
        <div
          key={LAYOUTS[layout]?.join(" ")}
          className={cx(styles.picture, "sq")}
          style={place(picture, bar)}
          data-active={active?.layout === layout || undefined}
        >
          {cells
            .filter((cell) => cell.layout === layout)
            .map((cell) => (
              <span
                key={cell.zone}
                className={cx(styles.cell, "sq")}
                style={place(cell.rect, picture)}
                data-active={(active?.layout === layout && active.zone === cell.zone) || undefined}
              />
            ))}
        </div>
      ))}
    </div>
  );
}
