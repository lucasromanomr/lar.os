// The interface font, for this device (like Animations): Nunito by default, Inter, or the
// system font. Both web fonts are bundled with the app (SIL OFL 1.1, see CREDITS.md); the
// browser downloads only the character ranges a page uses.
import "@fontsource-variable/nunito/wght.css";
import "@fontsource-variable/inter/wght.css";
import { deviceChoice } from "../lib/deviceChoice";

export const FONTS = ["nunito", "inter", "system"] as const;
export type FontChoice = (typeof FONTS)[number];

const font = deviceChoice<FontChoice>("lar.font", "font", FONTS);

export const parseFont = font.parse;
/** Writes the attribute the typography tokens read; the default needs none. */
export const applyFont = font.apply;
export const currentFont = font.current;
export const setFont = font.set;
/** Applies the stored choice before the first paint. */
export const initFont = font.init;
/** The font and its setter. */
export const useFont = font.use;
