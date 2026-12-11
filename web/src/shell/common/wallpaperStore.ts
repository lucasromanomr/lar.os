// The wallpaper to show, also before sign-in: the server setting once loaded, else the last one
// seen on this device (an uploaded image needs a session, so the sign-in screen shows the
// default instead). An upload is shown at once from the picked file, before any reload.
import { useSyncExternalStore } from "react";
import { customWallpaperUrl, settingsApi } from "@/api/settings";
import type { WallpaperDto } from "@/api/generated/WallpaperDto";
import { getServerSettings, patchServerSettings, publishServerSettings, subscribeServerSettings } from "./serverSettings";
import { DEFAULT_WALLPAPER, wallpaperImage } from "./wallpapers";

const CACHE_KEY = "lar.wallpaper";
let localUpload: string | null = null;
let version = Date.now();
const listeners = new Set<() => void>();

function readCache(): WallpaperDto {
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    const parsed = raw ? (JSON.parse(raw) as WallpaperDto) : null;
    return parsed?.kind === "builtin" && typeof parsed.id === "string" ? parsed : DEFAULT_WALLPAPER;
  } catch {
    return DEFAULT_WALLPAPER;
  }
}

function writeCache(wallpaper: WallpaperDto): void {
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(wallpaper));
  } catch {
    // Storage blocked: the sign-in screen shows the default.
  }
}

/** The selected wallpaper: the server's, or this device's last known one. */
export function currentWallpaper(): WallpaperDto {
  const wallpaper = getServerSettings()?.wallpaper;
  if (wallpaper) writeCache(wallpaper);
  return wallpaper ?? readCache();
}

const DARK_QUERY = "(prefers-color-scheme: dark)";

/** Whether the page shows its dark theme now: chosen in Appearance, or the system's when Auto. */
export function isDark(): boolean {
  // Server rendering (tests) has no document: light.
  if (typeof document === "undefined") return false;
  const theme = document.documentElement.dataset.theme;
  if (theme) return theme === "dark";
  return globalThis.matchMedia?.(DARK_QUERY).matches ?? false;
}

/** CSS image of the current wallpaper (the theme's version of a pair), or null for the default pair. */
export function currentWallpaperImage(): string | null {
  const wallpaper = currentWallpaper();
  const signedIn = getServerSettings() !== null;
  return wallpaperImage(wallpaper, localUpload ?? (signedIn ? customWallpaperUrl(version) : null), isDark());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  const off = subscribeServerSettings(listener);
  // Theme pairs switch with the theme: the Appearance choice (data-theme) or the system's.
  const themeObserver = new MutationObserver(listener);
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  const media = globalThis.matchMedia?.(DARK_QUERY);
  media?.addEventListener("change", listener);
  return () => {
    listeners.delete(listener);
    off();
    themeObserver.disconnect();
    media?.removeEventListener("change", listener);
  };
}

export function useWallpaperImage(): string | null {
  return useSyncExternalStore(subscribe, currentWallpaperImage, currentWallpaperImage);
}

export function chooseWallpaper(wallpaper: WallpaperDto): Promise<void> {
  return patchServerSettings({ wallpaper });
}

/** Uploads `file`, selects it on every device and shows it here right away. */
export async function uploadWallpaper(file: File): Promise<void> {
  const settings = await settingsApi.uploadWallpaper(file);
  if (localUpload) URL.revokeObjectURL(localUpload);
  localUpload = URL.createObjectURL(file);
  version = Date.now();
  publishServerSettings(settings);
  for (const listener of listeners) listener();
}
