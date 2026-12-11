import { useEffect, useLayoutEffect } from "react";
import { useWallpaperImage } from "./wallpaperStore";
import { tintFrom } from "./wallpaperTint";
import "./Wallpaper.css";

/** Puts the wallpaper on the page's root, or takes it off; `image` null is the default pair. */
export function showWallpaper(root: HTMLElement, image: string | null | undefined): void {
  if (image === undefined) {
    delete root.dataset.wallpaper;
    root.style.removeProperty("--wallpaper-image");
    return;
  }
  root.dataset.wallpaper = image ? "custom" : "default";
  if (image) root.style.setProperty("--wallpaper-image", `url("${image}")`);
  else root.style.removeProperty("--wallpaper-image");
}

/**
 * The background behind the desktop and the home screen, painted by the page itself (see
 * Wallpaper.css). Renders nothing. A chosen photo also tints the page under it, so the top of
 * the screen matches it while the picture loads.
 */
export function Wallpaper() {
  const image = useWallpaperImage();
  useEffect(() => tintFrom(image), [image]);
  useLayoutEffect(() => {
    showWallpaper(document.documentElement, image);
    return () => showWallpaper(document.documentElement, undefined);
  }, [image]);
  return null;
}
