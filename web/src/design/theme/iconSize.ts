// How big app icons are on this device: the desktop icons, the Dock and the handheld home screen.
// Separate from Density, which scales the whole interface: here only the icons (and the cells and
// Dock that hold them) grow or shrink. The tokens read `data-icon-size` (`--icon-scale`).
import { deviceChoice } from "../lib/deviceChoice";

export const ICON_SIZES = ["medium", "xsmall", "small", "large", "xlarge"] as const;
export type IconSize = (typeof ICON_SIZES)[number];

/** The sizes as Settings lists them, largest to smallest (like Density). */
export const ICON_SIZE_ORDER: readonly IconSize[] = ["xlarge", "large", "medium", "small", "xsmall"];

/** The scale of each size; layout.css holds the same numbers as `--icon-scale`. */
export const ICON_SCALE: Readonly<Record<IconSize, number>> = { xsmall: 0.76, small: 0.88, medium: 1, large: 1.15, xlarge: 1.3 };

const iconSize = deviceChoice<IconSize>("lar.iconSize", "iconSize", ICON_SIZES);

export const parseIconSize = iconSize.parse;
export const applyIconSize = iconSize.apply;
/** Applies the stored icon size before the first paint. */
export const initIconSize = iconSize.init;
/** The icon size and its setter. */
export const useIconSize = iconSize.use;
/** The scale factor of the chosen icon size, re-rendering when it changes. */
export const useIconScale = (): number => ICON_SCALE[iconSize.use()[0]];
