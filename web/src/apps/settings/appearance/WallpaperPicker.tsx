import { ImageUp } from "@/design/icons";
import { type ChangeEvent, useRef, useState } from "react";
import type { WallpaperDto } from "@/api/generated/WallpaperDto";
import { apiErrorKey } from "@/api/errorKey";
import { ListGroup, Spinner, cx } from "@/design";
import { t } from "@/i18n";
import { chooseWallpaper, currentWallpaperImage, uploadWallpaper } from "@/shell/common/wallpaperStore";
import { CATEGORIES, WALLPAPERS, type WallpaperCategory, sameWallpaper, thumbUrl } from "@/shell/common/wallpapers";
import styles from "./WallpaperPicker.module.css";

const TITLES: Record<WallpaperCategory, "wallpaper.group.laros" | "wallpaper.group.abstract" | "wallpaper.group.earth" | "wallpaper.group.space"> = {
  laros: "wallpaper.group.laros",
  abstract: "wallpaper.group.abstract",
  earth: "wallpaper.group.earth",
  space: "wallpaper.group.space",
};
const ACCEPT = "image/jpeg,image/png,image/webp";
const MAX_BYTES = 20 * 1024 * 1024;

/** Built-in wallpapers by category, the uploaded one, and a tile to upload a new image. */
export function WallpaperPicker({ selected }: { selected: WallpaperDto }) {
  const input = useRef<HTMLInputElement>(null);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const pick = (wallpaper: WallpaperDto) => {
    setError(null);
    chooseWallpaper(wallpaper).catch((e: unknown) => setError(t(apiErrorKey(e, {}, "wallpaper.error.save"))));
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

  return (
    <ListGroup title={t("wallpaper.title")} footer={error ? <span role="alert" className={styles.error}>{error}</span> : t("wallpaper.hint")}>
      <div className={styles.picker}>
        {CATEGORIES.map((category) => (
          <div key={category} className={styles.group} role="radiogroup" aria-label={t(TITLES[category])}>
            <p className={styles.groupTitle}>{t(TITLES[category])}</p>
            <div className={styles.grid}>
              {WALLPAPERS.filter((w) => w.category === category).map((w) => {
                const value: WallpaperDto = { kind: "builtin", id: w.id };
                return (
                  <button key={w.id} type="button" role="radio" aria-checked={sameWallpaper(selected, value)} className={styles.option} onClick={() => pick(value)}>
                    <img className={cx(styles.thumb, "sq")} src={thumbUrl(w.id)} alt="" loading="lazy" decoding="async" draggable={false} />
                    {w.tone === "auto" && <span className={styles.pairBadge}>{t("wallpaper.followsTheme")}</span>}
                    <span className={styles.name}>{t(w.name)}</span>
                  </button>
                );
              })}
            </div>
          </div>
        ))}
        <div className={styles.group}>
          <p className={styles.groupTitle}>{t("wallpaper.group.yours")}</p>
          <div className={styles.grid}>
            {custom && (
              <button type="button" role="radio" aria-checked className={styles.option}>
                <img className={cx(styles.thumb, "sq")} src={custom} alt="" decoding="async" draggable={false} />
                <span className={styles.name}>{t("wallpaper.custom")}</span>
              </button>
            )}
            <button type="button" className={styles.option} disabled={sending} onClick={() => input.current?.click()}>
              <span className={cx(styles.thumb, styles.upload, "sq")}>{sending ? <Spinner label={t("wallpaper.uploading")} /> : <ImageUp aria-hidden="true" />}</span>
              <span className={styles.name}>{custom ? t("wallpaper.replace") : t("wallpaper.upload")}</span>
            </button>
            <input ref={input} type="file" accept={ACCEPT} hidden onChange={upload} />
          </div>
        </div>
      </div>
    </ListGroup>
  );
}
