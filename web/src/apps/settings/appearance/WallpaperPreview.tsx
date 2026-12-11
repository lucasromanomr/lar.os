import { Check, ChevronLeft, ChevronRight, X } from "@/design/icons";
import { Dialog } from "radix-ui";
import { type KeyboardEvent, type PointerEvent, useRef } from "react";
import { Button, IconButton } from "@/design";
import { t } from "@/i18n";
import type { BuiltinWallpaper } from "@/shell/common/wallpapers";
import { fullUrl, thumbUrl } from "@/shell/common/wallpapers";
import { isDark } from "@/shell/common/wallpaperStore";
import styles from "./WallpaperPreview.module.css";

export type WallpaperPreviewProps = {
  /** Every built-in wallpaper in picker order, and the one on screen. */
  wallpapers: readonly BuiltinWallpaper[];
  index: number;
  onIndex: (index: number) => void;
  /** The wallpaper in use now, to show "In use" instead of "Use this". */
  selectedId: string | null;
  onUse: (id: string) => void;
  onClose: () => void;
};

/** A horizontal swipe this long (px) moves to the next or previous wallpaper. */
const SWIPE = 48;

/**
 * The wallpaper filling the whole screen, as the desktop would show it, with close, previous and
 * next (arrow keys and sideways swipes too) and a button to use it. The small picture shows at
 * once, blurred, while the full one loads, which matters on a Raspberry Pi over Wi-Fi.
 */
export function WallpaperPreview({ wallpapers, index, onIndex, selectedId, onUse, onClose }: WallpaperPreviewProps) {
  const swipe = useRef<number | null>(null);
  const wallpaper = wallpapers[index];
  if (!wallpaper) return null;
  const step = (by: number) => onIndex((index + by + wallpapers.length) % wallpapers.length);
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ArrowLeft") step(-1);
    if (event.key === "ArrowRight") step(1);
  };
  const down = (event: PointerEvent) => {
    swipe.current = event.pointerType === "mouse" ? null : event.clientX;
  };
  const up = (event: PointerEvent) => {
    if (swipe.current === null) return;
    const dx = event.clientX - swipe.current;
    swipe.current = null;
    if (Math.abs(dx) >= SWIPE) step(dx < 0 ? 1 : -1);
  };
  const inUse = selectedId === wallpaper.id;
  const name = t(wallpaper.name);

  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Content className={styles.content} onKeyDown={onKeyDown} aria-describedby={undefined}
          onOpenAutoFocus={(event) => (event.preventDefault(), (event.currentTarget as HTMLElement).focus())}>
          <div className={styles.stage} style={{ backgroundImage: `url("${thumbUrl(wallpaper.id)}")` }} onPointerDown={down} onPointerUp={up} onPointerCancel={() => (swipe.current = null)}>
            <img key={wallpaper.id} className={styles.image} src={fullUrl(wallpaper.id, isDark())} alt="" draggable={false} />
          </div>
          <IconButton className={styles.close} label={t("wallpaper.previewClose")} size="lg" onClick={onClose}>
            <X aria-hidden="true" />
          </IconButton>
          {wallpapers.length > 1 && (
            <>
              <IconButton className={styles.prev} label={t("wallpaper.previous")} size="lg" onClick={() => step(-1)}>
                <ChevronLeft aria-hidden="true" />
              </IconButton>
              <IconButton className={styles.next} label={t("wallpaper.next")} size="lg" onClick={() => step(1)}>
                <ChevronRight aria-hidden="true" />
              </IconButton>
            </>
          )}
          <div className={`${styles.bar} material sq`}>
            <div className={styles.titles}>
              <Dialog.Title className={`${styles.title} truncate`}>{name}</Dialog.Title>
              <p className={styles.position}>{t("wallpaper.position", { n: index + 1, total: wallpapers.length })}</p>
            </div>
            {inUse ? (
              <span className={styles.inUse}>
                <Check aria-hidden="true" />
                {t("wallpaper.inUse")}
              </span>
            ) : (
              <Button variant="primary" onClick={() => onUse(wallpaper.id)}>
                {t("wallpaper.useThis")}
              </Button>
            )}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
