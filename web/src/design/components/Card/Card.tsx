import type { HTMLAttributes } from "react";
import { cx } from "../../lib/cx";
import styles from "./Card.module.css";

const PADDING = { none: "padNone", sm: "padSm", md: "padMd", lg: "padLg" } as const;

export type CardProps = HTMLAttributes<HTMLElement> & {
  /** Rendered element; `section` when the card has its own heading. */
  as?: "div" | "section" | "article" | "li";
  /** inset = grey tile inside a card (stat boxes), raised = white card on the panel. */
  variant?: "raised" | "inset";
  padding?: "none" | "sm" | "md" | "lg";
  /** Adds hover and press feedback for cards that are buttons or links. */
  interactive?: boolean;
};

/** Rounded content container. The base of widgets, settings groups and file tiles. */
export function Card({ as: Tag = "div", variant = "raised", padding = "md", interactive, className, ...rest }: CardProps) {
  return (
    <Tag
      className={cx(styles.card, styles[variant], styles[PADDING[padding]], interactive && styles.interactive, "sq", className)}
      {...rest}
    />
  );
}
