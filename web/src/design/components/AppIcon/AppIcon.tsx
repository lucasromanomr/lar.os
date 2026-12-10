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
  /** Edge length: px, or any CSS length for a size that follows the screen (`clamp(48px, 8vw, 64px)`). Dock 48, launcher 64, sidebar 28, list 22. */
  size?: number | string;
  /** A soft shadow under the tile, for icons that sit on a wallpaper or a busy background. */
  shadow?: boolean;
  /** Image (installed app logo) shown on a white tile instead of the glyph. Falls back to the glyph when it fails to load. */
  src?: string | null;
  className?: string;
};

/**
 * A squircle tile with a vertical gradient and a white glyph, the shape every app and sidebar
 * entry uses. Decorative: the label next to it names the thing.
 */
export function AppIcon({ icon: Icon, tone, size = 48, shadow = false, src, className }: AppIconProps) {
  // Which source failed; any change of `src` clears it, so every new source gets one try.
  const [failed, setFailed] = useState(false);
  const [shown, setShown] = useState(src);
  if (shown !== src) {
    setShown(src);
    setFailed(false);
  }
  const image = src && !failed ? src : null;
  const edge = typeof size === "number" ? `${size}px` : size;
  const tile = (
    <span
      className={cx(styles.icon, image && styles.image, "sq", "sq-clip", !shadow && className)}
      data-tone={image ? undefined : tone}
      style={shadow ? undefined : ({ "--size": edge } as CSSProperties)}
      aria-hidden="true"
    >
      {image ? (
        <img src={image} alt="" draggable={false} onError={() => setFailed(true)} />
      ) : (
        <Icon strokeWidth={2.1} />
      )}
    </span>
  );
  // The squircle mask would cut a shadow drawn on the tile itself, so it goes on a wrapper.
  return shadow ? (
    <span className={cx(styles.lifted, className)} style={{ "--size": edge } as CSSProperties} aria-hidden="true">
      {tile}
    </span>
  ) : (
    tile
  );
}
