import type { IconComponent } from "../../icons";
import { type CSSProperties, useState } from "react";
import { cx } from "../../lib/cx";
import styles from "./AppIcon.module.css";

export type Tone =
  | "blue" | "indigo" | "purple" | "pink" | "red" | "orange"
  | "yellow" | "green" | "teal" | "cyan" | "graphite" | "dark";

export type AppIconProps = {
  icon: IconComponent;
  tone: Tone;
  /** Edge length in px. Dock 48, launcher 64, sidebar 28, list 22. */
  size?: number;
  /** Image (installed app logo) shown on a white tile instead of the glyph. Falls back to the glyph when it fails to load. */
  src?: string | null;
  className?: string;
};

/**
 * A squircle tile with a vertical gradient and a white glyph, the shape every app and sidebar
 * entry uses. Decorative: the label next to it names the thing.
 */
export function AppIcon({ icon: Icon, tone, size = 48, src, className }: AppIconProps) {
  // Which source failed; any change of `src` clears it, so every new source gets one try.
  const [failed, setFailed] = useState(false);
  const [shown, setShown] = useState(src);
  if (shown !== src) {
    setShown(src);
    setFailed(false);
  }
  const image = src && !failed ? src : null;
  return (
    <span
      className={cx(styles.icon, image && styles.image, "sq", "sq-clip", className)}
      data-tone={image ? undefined : tone}
      style={{ "--size": `${size}px`, "--sq-r": `${Math.round(size * 0.225)}px` } as CSSProperties}
      aria-hidden="true"
    >
      {image ? (
        <img src={image} alt="" draggable={false} onError={() => setFailed(true)} />
      ) : (
        <Icon strokeWidth={2.1} />
      )}
    </span>
  );
}
