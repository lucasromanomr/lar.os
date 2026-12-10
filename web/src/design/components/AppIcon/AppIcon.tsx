import type { LucideIcon } from "lucide-react";
import type { CSSProperties } from "react";
import { cx } from "../../lib/cx";
import styles from "./AppIcon.module.css";

export type Tone =
  | "blue" | "indigo" | "purple" | "pink" | "red" | "orange"
  | "yellow" | "green" | "teal" | "cyan" | "graphite" | "dark";

export type AppIconProps = {
  icon: LucideIcon;
  tone: Tone;
  /** Edge length in px. Dock 48, launcher 64, sidebar 28, list 22. */
  size?: number;
  /** Image (installed app logo) shown on a white tile instead of the glyph. */
  src?: string;
  className?: string;
};

/**
 * A squircle tile with a vertical gradient and a white glyph, the shape every app and sidebar
 * entry uses. Decorative: the label next to it names the thing.
 */
export function AppIcon({ icon: Icon, tone, size = 48, src, className }: AppIconProps) {
  return (
    <span
      className={cx(styles.icon, src && styles.image, "sq", "sq-clip", className)}
      data-tone={src ? undefined : tone}
      style={{ "--size": `${size}px`, "--sq-r": `${Math.round(size * 0.225)}px` } as CSSProperties}
      aria-hidden="true"
    >
      {src ? <img src={src} alt="" draggable={false} /> : <Icon strokeWidth={2.1} />}
    </span>
  );
}
