// How big app icons are on this device, in two separate choices: the icons on the desktop and
// the handheld home screen, and the icons in the Dock (desktop and handheld). Separate from
// Density, which scales the whole interface: here only the icons (and the cells and Dock that
// hold them) grow or shrink. The tokens read `data-icon-size` (`--icon-scale`) and
// `data-dock-icon-size` (`--dock-icon-scale`).
import { deviceChoice } from "../lib/deviceChoice";

export const ICON_SIZES = ["medium", "xsmall", "small", "large", "xlarge"] as const;
export type IconSize = (typeof ICON_SIZES)[number];

/** The sizes as Settings lists them, largest to smallest (like Density). */
export const ICON_SIZE_ORDER: readonly IconSize[] = ["xlarge", "large", "medium", "small", "xsmall"];

/** The scale of each size; layout.css holds the same numbers as `--icon-scale` and `--dock-icon-scale`. */
export const ICON_SCALE: Readonly<Record<IconSize, number>> = { xsmall: 0.76, small: 0.88, medium: 1, large: 1.15, xlarge: 1.3 };

const iconSize = deviceChoice<IconSize>("lar.iconSize", "iconSize", ICON_SIZES);
const dockIconSize = deviceChoice<IconSize>("lar.dockIconSize", "dockIconSize", ICON_SIZES);

export const parseIconSize = iconSize.parse;
export const applyIconSize = iconSize.apply;
export const applyDockIconSize = dockIconSize.apply;
/** Applies both stored icon sizes before the first paint. */
export const initIconSize = (): void => {
  iconSize.init();
  dockIconSize.init();
};
/** Size of the desktop and home screen icons, and its setter. */
export const useIconSize = iconSize.use;
/** Size of the Dock icons, and its setter. */
export const useDockIconSize = dockIconSize.use;
/** The scale factor of the desktop and home screen icons, re-rendering when it changes. */
export const useIconScale = (): number => ICON_SCALE[iconSize.use()[0]];
