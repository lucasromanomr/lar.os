import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react";
import type { SVGProps } from "react";
import { PackSvg } from "./PackSvg";
import { useIconPackData } from "./packStore";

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
 * Turns a catalog entry into a component. `name` is the entry's name, which the other icon packs
 * use to find their own drawing; `icon` is the Hugeicons glyph drawn when Hugeicons is the pack
 * (the default) or the pack lacks the name. Glyphs are decorative unless the caller labels them,
 * so they are hidden from screen readers by default.
 */
export function glyph(name: string, icon: IconSvgElement, motion?: IconMotion): IconComponent {
  function Glyph({ size = 24, strokeWidth = 1.75, ...rest }: IconProps) {
    const pack = useIconPackData();
    const body = pack?.icons[name];
    if (pack && body) return <PackSvg pack={pack} body={body} size={size} strokeWidth={strokeWidth} motion={motion} {...rest} />;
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
  Glyph.displayName = name;
  return Glyph;
}
