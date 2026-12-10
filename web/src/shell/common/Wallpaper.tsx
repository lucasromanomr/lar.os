import styles from "./Wallpaper.module.css";

/** Full-screen background behind the desktop and the home screen. Decorative. */
export function Wallpaper() {
  return <div className={styles.wallpaper} aria-hidden="true" />;
}
