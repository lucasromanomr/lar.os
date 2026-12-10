// How roomy the interface is, for this device: Default, Compact (more fits on a small
// screen) or Large (bigger targets and text). The layout tokens read `data-density`.
import { deviceChoice } from "../lib/deviceChoice";

export const DENSITIES = ["default", "compact", "large"] as const;
export type Density = (typeof DENSITIES)[number];

const density = deviceChoice<Density>("lar.density", "density", DENSITIES);

export const parseDensity = density.parse;
export const applyDensity = density.apply;
/** Applies the stored density before the first paint. */
export const initDensity = density.init;
/** The density and its setter. */
export const useDensity = density.use;
