// How roomy the interface is, for this device: Large (bigger targets and text), Default,
// or one of three tighter steps (Compact, Small, Smallest) that fit more on a screen. The layout tokens read `data-density`.
import { deviceChoice } from "../lib/deviceChoice";

export const DENSITIES = ["default", "compact", "large", "small", "smallest"] as const;
export type Density = (typeof DENSITIES)[number];

/** The densities as Settings lists them, largest to smallest. */
export const DENSITY_ORDER: readonly Density[] = ["large", "default", "compact", "small", "smallest"];

const density = deviceChoice<Density>("lar.density", "density", DENSITIES);

export const parseDensity = density.parse;
export const applyDensity = density.apply;
/** Applies the stored density before the first paint. */
export const initDensity = density.init;
/** The density and its setter. */
export const useDensity = density.use;
