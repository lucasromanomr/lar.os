import { ChevronLeft, ChevronRight, Maximize2 } from "@/design/icons";
import { type ReactNode, useRef } from "react";
import { cx } from "@/design";
import { t } from "@/i18n";
import styles from "./WallpaperPicker.module.css";

export type WallpaperTileProps = {
  id: string;
  name: string;
  image: string;
  selected: boolean;
  /** Small label over the picture ("Light & dark"). */
  badge?: string;
  onTap: (id: string) => void;
  /** Opens the full-screen preview; tiles without one (an uploaded image) show no expand button. */
  onPreview?: (id: string) => void;
};

/** One wallpaper in a row: a tap picks it, a double tap or the expand button previews it full screen. */
export function WallpaperTile({ id, name, image, selected, badge, onTap, onPreview }: WallpaperTileProps) {
  return (
    <div className={styles.item}>
      <button type="button" role="radio" aria-checked={selected} className={styles.option} onClick={() => onTap(id)}>
        <img className={cx(styles.thumb, "sq")} src={image} alt="" loading="lazy" decoding="async" draggable={false} />
        {badge && <span className={styles.pairBadge}>{badge}</span>}
        <span className={styles.name}>{name}</span>
      </button>
      {onPreview && (
        <button type="button" className={styles.expand} aria-label={t("wallpaper.preview", { name })} title={t("wallpaper.preview", { name })} onClick={() => onPreview(id)}>
          <Maximize2 aria-hidden="true" />
        </button>
      )}
    </div>
  );
}

/**
 * A category of wallpapers as a row that scrolls sideways and snaps to each picture, with
 * previous/next buttons for a mouse (a finger or a trackpad just swipes).
 */
export function WallpaperRow({ title, radio = true, children }: { title: string; radio?: boolean; children: ReactNode }) {
  const strip = useRef<HTMLDivElement>(null);
  const page = (direction: 1 | -1) => {
    const el = strip.current;
    if (el) el.scrollBy({ left: direction * el.clientWidth * 0.8, behavior: "smooth" });
  };
  return (
    <section className={styles.group} aria-label={title}>
      <div className={styles.groupHead}>
        <p className={styles.groupTitle}>{title}</p>
        <div className={styles.arrows}>
          <button type="button" className={styles.arrow} aria-label={t("wallpaper.scrollBack")} title={t("wallpaper.scrollBack")} onClick={() => page(-1)}>
            <ChevronLeft aria-hidden="true" />
          </button>
          <button type="button" className={styles.arrow} aria-label={t("wallpaper.scrollForward")} title={t("wallpaper.scrollForward")} onClick={() => page(1)}>
            <ChevronRight aria-hidden="true" />
          </button>
        </div>
      </div>
      <div ref={strip} className={styles.strip} role={radio ? "radiogroup" : "group"} aria-label={title}>
        {children}
      </div>
    </section>
  );
}
