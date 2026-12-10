import type { CSSProperties } from "react";
import { useWallpaperImage } from "./wallpaperStore";
import styles from "./Wallpaper.module.css";

/** Full-screen background behind the desktop and the home screen. Decorative. */
export function Wallpaper() {
  const image = useWallpaperImage();
  const style = image ? ({ "--wallpaper-image": `url("${image}")` } as CSSProperties) : undefined;
  return <div className={styles.wallpaper} data-custom={image ? "" : undefined} style={style} aria-hidden="true" />;
}
