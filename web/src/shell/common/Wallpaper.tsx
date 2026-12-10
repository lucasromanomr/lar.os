import { type CSSProperties, useEffect } from "react";
import { useWallpaperImage } from "./wallpaperStore";
import { tintFrom } from "./wallpaperTint";
import styles from "./Wallpaper.module.css";

/**
 * Full-screen background behind the desktop and the home screen. Decorative. A chosen photo
 * also tints the page behind the status bar, so the top of the screen matches it.
 */
export function Wallpaper() {
  const image = useWallpaperImage();
  useEffect(() => tintFrom(image), [image]);
  const style = image ? ({ "--wallpaper-image": `url("${image}")` } as CSSProperties) : undefined;
  return <div className={styles.wallpaper} data-custom={image ? "" : undefined} style={style} aria-hidden="true" />;
}
