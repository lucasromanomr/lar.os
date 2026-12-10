// Built-in wallpapers. "default" is LarOS's own pair (day and night follow the theme); the
// photos are public-domain Earth pictures taken from the International Space Station (NASA),
// credited in CREDITS.md. Files live in web/public/wallpapers: `<id>.webp` (2560 px wide) and
// `<id>-thumb.webp` (480 px) for the picker.
import type { WallpaperDto } from "@/api/generated/WallpaperDto";
import type { MessageKey } from "@/i18n";

export type WallpaperTone = "auto" | "light" | "dark";
export type BuiltinWallpaper = { id: string; tone: WallpaperTone; name: MessageKey };

export const WALLPAPERS: readonly BuiltinWallpaper[] = [
  { id: "default", tone: "auto", name: "wallpaper.default" },
  { id: "bahamas-shallows", tone: "light", name: "wallpaper.bahamasShallows" },
  { id: "bahamas-blue", tone: "light", name: "wallpaper.bahamasBlue" },
  { id: "patagonia-ice", tone: "light", name: "wallpaper.patagoniaIce" },
  { id: "andes-snow", tone: "light", name: "wallpaper.andesSnow" },
  { id: "aurora-green", tone: "dark", name: "wallpaper.auroraGreen" },
  { id: "aurora-limb", tone: "dark", name: "wallpaper.auroraLimb" },
  { id: "orbit-sunset", tone: "dark", name: "wallpaper.orbitSunset" },
  { id: "twilight-limb", tone: "dark", name: "wallpaper.twilightLimb" },
];

export const DEFAULT_WALLPAPER: WallpaperDto = { kind: "builtin", id: "default" };

/** Picker image of a built-in wallpaper. */
export function thumbUrl(id: string): string {
  return id === "default" ? "/wallpapers/lar-day.svg" : `/wallpapers/${id}-thumb.webp`;
}

/**
 * The image to paint, or null for LarOS's own day/night pair (drawn by CSS). An unknown id (a
 * wallpaper removed in a later version) also falls back to the default.
 */
export function wallpaperImage(wallpaper: WallpaperDto, customUrl: string | null): string | null {
  if (wallpaper.kind === "custom") return customUrl;
  const known = WALLPAPERS.some((w) => w.id === wallpaper.id && w.id !== "default");
  return known ? `/wallpapers/${wallpaper.id}.webp` : null;
}

export function sameWallpaper(a: WallpaperDto, b: WallpaperDto): boolean {
  return a.kind === b.kind && (a.kind === "custom" || (b.kind === "builtin" && a.id === b.id));
}
