import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react";
import type { SVGProps } from "react";

/** How a glyph moves when the control around it is hovered or focused (see motion.css). */
export type IconMotion = "spin" | "down" | "up" | "forward" | "back" | "wiggle" | "pop" | "pulse";

export type IconProps = Omit<SVGProps<SVGSVGElement>, "ref"> & {
  /** Edge length in px; CSS width/height win when set. */
  size?: number | string;
  strokeWidth?: number;
};

/** Every icon of the catalog: a component that draws one glyph. */
export type IconComponent = ((props: IconProps) => React.JSX.Element) & { displayName?: string };

/**
 * Turns a Hugeicons glyph into a component of the catalog. Glyphs are decorative unless the
 * caller labels them, so they are hidden from screen readers by default.
 */
export function glyph(icon: IconSvgElement, motion?: IconMotion): IconComponent {
  function Glyph({ size = 24, strokeWidth = 1.75, ...rest }: IconProps) {
    return (
      <HugeiconsIcon
        icon={icon}
        size={size}
        strokeWidth={strokeWidth}
        aria-hidden={rest["aria-label"] ? undefined : true}
        data-motion={motion}
        {...rest}
      />
    );
  }
  return Glyph;
}
