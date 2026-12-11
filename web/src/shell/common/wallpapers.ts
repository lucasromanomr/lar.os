// Built-in wallpapers, in five categories:
// - LarOS: the default dunes (CSS paints the day or night version with the theme).
// - Abstract: LarOS's own art (scripts/wallpapers/generate.py), each a light and a dark SVG
//   that follow the theme.
// - Landscapes: CC0 photos from Unsplash's early years (before its own license, June 2017),
//   imported to Wikimedia Commons, credited in CREDITS.md, as the Earth and Space photos below.
// - Earth and Space: public-domain NASA photos (ISS crew Earth observations, Hubble, Webb,
//   Cassini), credited in CREDITS.md, as `<id>.webp` (2560 px) and `<id>-thumb.webp` (480 px).
import type { WallpaperDto } from "@/api/generated/WallpaperDto";
import type { MessageKey } from "@/i18n";

export type WallpaperCategory = "laros" | "landscapes" | "abstract" | "earth" | "space";
/** `auto` has a light and a dark version and follows the theme. */
export type WallpaperTone = "auto" | "light" | "dark";
export type BuiltinWallpaper = { id: string; category: WallpaperCategory; tone: WallpaperTone; name: MessageKey };

const art = (id: string, name: MessageKey): BuiltinWallpaper => ({ id, category: "abstract", tone: "auto", name });
const land = (id: string, tone: WallpaperTone, name: MessageKey): BuiltinWallpaper => ({ id, category: "landscapes", tone, name });
const earth = (id: string, tone: WallpaperTone, name: MessageKey): BuiltinWallpaper => ({ id, category: "earth", tone, name });
const space = (id: string, name: MessageKey): BuiltinWallpaper => ({ id, category: "space", tone: "dark", name });

export const WALLPAPERS: readonly BuiltinWallpaper[] = [
  { id: "default", category: "laros", tone: "auto", name: "wallpaper.default" },
  land("moraine-peaks", "light", "wallpaper.morainePeaks"),
  land("turquoise-lake", "light", "wallpaper.turquoiseLake"),
  land("azure-lake", "light", "wallpaper.azureLake"),
  land("half-dome", "light", "wallpaper.halfDome"),
  land("yosemite-valley", "dark", "wallpaper.yosemiteValley"),
  land("matterhorn", "dark", "wallpaper.matterhorn"),
  land("pink-peaks", "dark", "wallpaper.pinkPeaks"),
  land("blue-ridges", "dark", "wallpaper.blueRidges"),
  land("amber-ridges", "dark", "wallpaper.amberRidges"),
  land("canyon-valley", "light", "wallpaper.canyonValley"),
  land("mossy-falls", "light", "wallpaper.mossyFalls"),
  land("golden-valley", "light", "wallpaper.goldenValley"),
  land("misty-forest", "light", "wallpaper.mistyForest"),
  land("frozen-forest", "light", "wallpaper.frozenForest"),
  land("namib-dunes", "light", "wallpaper.namibDunes"),
  land("coast-arch", "light", "wallpaper.coastArch"),
  land("cliff-coast", "light", "wallpaper.cliffCoast"),
  land("paradise-beach", "light", "wallpaper.paradiseBeach"),
  land("aurora-forest", "dark", "wallpaper.auroraForest"),
  land("lofoten-aurora", "dark", "wallpaper.lofotenAurora"),
  art("mesh-aurora", "wallpaper.meshAurora"),
  art("mesh-lagoon", "wallpaper.meshLagoon"),
  art("mesh-peach", "wallpaper.meshPeach"),
  art("mesh-violet", "wallpaper.meshViolet"),
  art("waves-sunrise", "wallpaper.wavesSunrise"),
  art("waves-ocean", "wallpaper.wavesOcean"),
  art("waves-hills", "wallpaper.wavesHills"),
  art("prism", "wallpaper.prism"),
  earth("bahamas-shallows", "light", "wallpaper.bahamasShallows"),
  earth("bahamas-blue", "light", "wallpaper.bahamasBlue"),
  earth("andros-reefs", "light", "wallpaper.androsReefs"),
  earth("patagonia-ice", "light", "wallpaper.patagoniaIce"),
  earth("andes-snow", "light", "wallpaper.andesSnow"),
  earth("cloud-sea", "light", "wallpaper.cloudSea"),
  earth("sahara-dunes", "light", "wallpaper.saharaDunes"),
  earth("aurora-green", "dark", "wallpaper.auroraGreen"),
  earth("aurora-limb", "dark", "wallpaper.auroraLimb"),
  earth("city-lights", "dark", "wallpaper.cityLights"),
  earth("orbit-sunset", "dark", "wallpaper.orbitSunset"),
  earth("twilight-limb", "dark", "wallpaper.twilightLimb"),
  earth("blue-limb", "dark", "wallpaper.blueLimb"),
  space("cosmic-cliffs", "wallpaper.cosmicCliffs"),
  space("pillars", "wallpaper.pillars"),
  space("deep-field", "wallpaper.deepField"),
  space("saturn-shadow", "wallpaper.saturnShadow"),
];

/** Categories in picker order; WALLPAPERS lists them in the same order, which the preview steps through. */
export const CATEGORIES: readonly WallpaperCategory[] = ["laros", "landscapes", "abstract", "earth", "space"];

export const DEFAULT_WALLPAPER: WallpaperDto = { kind: "builtin", id: "default" };

const find = (id: string) => WALLPAPERS.find((w) => w.id === id);

/** Picker image of a built-in wallpaper (the light version of a theme pair). */
export function thumbUrl(id: string): string {
  if (id === "default") return "/wallpapers/lar-day.svg";
  return find(id)?.category === "abstract" ? `/wallpapers/${id}-light.svg` : `/wallpapers/${id}-thumb.webp`;
}

/**
 * The image to paint, or null for LarOS's own day/night pair (drawn by CSS). `dark` picks the
 * version of a theme pair. An unknown id (a wallpaper removed in a later version) also falls
 * back to the default.
 */
export function wallpaperImage(wallpaper: WallpaperDto, customUrl: string | null, dark = false): string | null {
  if (wallpaper.kind === "custom") return customUrl;
  const known = find(wallpaper.id);
  if (!known || known.id === "default") return null;
  if (known.category === "abstract") return `/wallpapers/${known.id}-${dark ? "dark" : "light"}.svg`;
  return `/wallpapers/${known.id}.webp`;
}

/** The full-size image of a built-in wallpaper, for a preview: the version for `dark` of a theme pair. */
export function fullUrl(id: string, dark: boolean): string {
  if (id === "default") return `/wallpapers/lar-${dark ? "night" : "day"}.svg`;
  return wallpaperImage({ kind: "builtin", id }, null, dark) ?? thumbUrl(id);
}

export function sameWallpaper(a: WallpaperDto, b: WallpaperDto): boolean {
  return a.kind === b.kind && (a.kind === "custom" || (b.kind === "builtin" && a.id === b.id));
}
