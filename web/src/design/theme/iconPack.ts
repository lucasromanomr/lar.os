// Which icon pack draws the catalog on this device. Hugeicons ships in the main bundle; every
// other pack is its own chunk, loaded only when chosen. The catalog names stay the same, so a
// screen never knows which pack is in use (icons/glyph.tsx).
import { setIconPackData, type IconPackData } from "../icons/packStore";
import { deviceChoice } from "../lib/deviceChoice";

export const ICON_PACKS = ["hugeicons", "lucide", "phosphor", "tabler", "fluent", "material", "mingcute"] as const;
export type IconPack = (typeof ICON_PACKS)[number];

type Load = () => Promise<{ default: unknown }>;
const LOADERS: Readonly<Record<Exclude<IconPack, "hugeicons">, Load>> = {
  lucide: () => import("../icons/packs/lucide.json"),
  phosphor: () => import("../icons/packs/phosphor.json"),
  tabler: () => import("../icons/packs/tabler.json"),
  fluent: () => import("../icons/packs/fluent.json"),
  material: () => import("../icons/packs/material.json"),
  mingcute: () => import("../icons/packs/mingcute.json"),
};

const pack = deviceChoice<IconPack>("lar.iconPack", "iconPack", ICON_PACKS);
let wanted: IconPack = "hugeicons";

/** Draws the catalog with `next`, once its chunk arrives; a later choice wins over a slow load. */
async function show(next: IconPack): Promise<void> {
  wanted = next;
  if (next === "hugeicons") return setIconPackData(null);
  try {
    const data = (await LOADERS[next]()).default as IconPackData;
    if (wanted === next) setIconPackData(data);
  } catch {
    // An unreachable chunk (offline, stale build) keeps the icons already on screen.
  }
}

export const parseIconPack = pack.parse;
/** Applies the stored pack; resolves once its icons are ready, so the first paint uses them. */
export const initIconPack = (): Promise<void> => {
  pack.init();
  return show(pack.current());
};
/** The pack in use and its setter. */
export function useIconPack(): [IconPack, (next: IconPack) => void] {
  const [value, set] = pack.use();
  return [
    value,
    (next) => {
      set(next);
      void show(next);
    },
  ];
}
