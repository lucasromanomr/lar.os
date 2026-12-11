import type { IconMotion, IconProps } from "./glyph";
import type { IconPackData } from "./packStore";

type PackSvgProps = Omit<IconProps, "size" | "strokeWidth"> & {
  pack: Pick<IconPackData, "size" | "stroke">;
  body: string;
  size: number | string;
  strokeWidth: number;
  motion?: IconMotion;
};

/**
 * Draws one icon of a generated pack. The body comes from the JSON written at build time by
 * scripts/icon-packs from the bundled icon sets, never from user input, so it is set as markup.
 */
export function PackSvg({ pack, body, size, strokeWidth, motion, ...rest }: PackSvgProps) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox={`0 0 ${pack.size} ${pack.size}`}
      width={size}
      height={size}
      fill="none"
      // Line packs are drawn on a 24 grid like Hugeicons, so the same width looks the same.
      strokeWidth={pack.stroke ? (strokeWidth * pack.size) / 24 : undefined}
      aria-hidden={rest["aria-label"] ? undefined : true}
      data-motion={motion}
      {...rest}
      dangerouslySetInnerHTML={{ __html: body }}
    />
  );
}
