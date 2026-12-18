import { ImageUp } from "@/design/icons";
import { type ChangeEvent, useRef, useState } from "react";
import type { WallpaperDto } from "@/api/generated/WallpaperDto";
import { apiErrorKey } from "@/api/errorKey";
import { ListGroup, Spinner, cx } from "@/design";
import { t } from "@/i18n";
import { chooseWallpaper, currentWallpaperImage, uploadWallpaper } from "@/shell/common/wallpaperStore";
import { CATEGORIES, WALLPAPERS, type WallpaperCategory, sameWallpaper, thumbUrl } from "@/shell/common/wallpapers";
import { type Tap, isDoubleTap } from "./doubleTap";
import { WallpaperPreview } from "./WallpaperPreview";
import { WallpaperRow, WallpaperTile } from "./WallpaperRow";
import styles from "./WallpaperPicker.module.css";

const TITLES: Record<WallpaperCategory, `wallpaper.group.${WallpaperCategory}`> = {
  laros: "wallpaper.group.laros",
  landscapes: "wallpaper.group.landscapes",
  abstract: "wallpaper.group.abstract",
  earth: "wallpaper.group.earth",
  space: "wallpaper.group.space",
};
const ACCEPT = "image/jpeg,image/png,image/webp";
const MAX_BYTES = 20 * 1024 * 1024;

/**
 * Built-in wallpapers in a sideways-scrolling row per category, the uploaded one, and a tile to
 * upload a new image. A tap picks a wallpaper; a double tap (or its expand button) shows it full
 * screen first.
 */
export function WallpaperPicker({ selected }: { selected: WallpaperDto }) {
  const input = useRef<HTMLInputElement>(null);
  const lastTap = useRef<Tap | null>(null);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState<number | null>(null);

  const pick = (wallpaper: WallpaperDto) => {
    setError(null);
    chooseWallpaper(wallpaper).catch((e: unknown) => setError(t(apiErrorKey(e, {}, "wallpaper.error.save"))));
  };
  const preview = (id: string) => setPreviewing(WALLPAPERS.findIndex((w) => w.id === id));
  const tap = (id: string) => {
    const now = Date.now();
    const double = isDoubleTap(lastTap.current, id, now);
    lastTap.current = double ? null : { id, at: now };
    if (double) preview(id);
    else pick({ kind: "builtin", id });
  };
  const upload = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.currentTarget.files?.[0];
    event.currentTarget.value = "";
    if (!file) return;
    if (file.size > MAX_BYTES) return setError(t("wallpaper.error.tooBig"));
    setError(null);
    setSending(true);
    uploadWallpaper(file).then(
      () => setSending(false),
      (e: unknown) => (setSending(false), setError(t(apiErrorKey(e, { invalid: "wallpaper.error.type", http_413: "wallpaper.error.tooBig" }, "wallpaper.error.upload")))),
    );
  };
  const custom = selected.kind === "custom" ? currentWallpaperImage() : null;
  const selectedId = selected.kind === "builtin" ? selected.id : null;

  return (
    <ListGroup anchor="wallpaper.title" title={t("wallpaper.title")} footer={error ? <span role="alert" className={styles.error}>{error}</span> : t("wallpaper.hint")}>
      <div className={styles.picker}>
        {CATEGORIES.map((category) => (
          <WallpaperRow key={category} title={t(TITLES[category])}>
            {WALLPAPERS.filter((w) => w.category === category).map((w) => (
              <WallpaperTile key={w.id} id={w.id} name={t(w.name)} image={thumbUrl(w.id)} badge={w.tone === "auto" ? t("wallpaper.followsTheme") : undefined}
                selected={sameWallpaper(selected, { kind: "builtin", id: w.id })} onTap={tap} onPreview={preview} />
            ))}
          </WallpaperRow>
        ))}
        <WallpaperRow title={t("wallpaper.group.yours")} radio={false}>
          {custom && <WallpaperTile id="custom" name={t("wallpaper.custom")} image={custom} selected onTap={() => undefined} />}
          <div className={styles.item}>
            <button type="button" className={styles.option} disabled={sending} onClick={() => input.current?.click()}>
              <span className={cx(styles.thumb, styles.upload, "sq")}>{sending ? <Spinner label={t("wallpaper.uploading")} /> : <ImageUp aria-hidden="true" />}</span>
              <span className={styles.name}>{custom ? t("wallpaper.replace") : t("wallpaper.upload")}</span>
            </button>
          </div>
          <input ref={input} type="file" accept={ACCEPT} hidden onChange={upload} />
        </WallpaperRow>
      </div>
      {previewing !== null && previewing >= 0 && (
        <WallpaperPreview wallpapers={WALLPAPERS} index={previewing} onIndex={setPreviewing} selectedId={selectedId}
          onUse={(id) => (pick({ kind: "builtin", id }), setPreviewing(null))} onClose={() => setPreviewing(null)} />
      )}
    </ListGroup>
  );
}
