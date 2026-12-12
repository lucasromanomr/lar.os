import type { ButtonHTMLAttributes, ReactNode } from "react";
import { cx } from "../../lib/cx";
import { Tooltip } from "../Tooltip/Tooltip";
import styles from "./IconButton.module.css";

export type IconButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  /** Accessible name; also shown as a tooltip on hover and keyboard focus. */
  label: string;
  children: ReactNode;
  /** Window chrome uses the small glyph and surface inside a medium hit target. */
  size?: "sm" | "md" | "lg" | "window";
  /** filled = grey circle (window controls, toolbars), ghost = no fill until hover, accent = primary. */
  variant?: "filled" | "ghost" | "accent";
  /** Pressed state for toggles (sidebar, view mode). */
  pressed?: boolean;
};

/** Round icon-only button. Always has an accessible label. */
export function IconButton({ label, size = "md", variant = "filled", pressed, className, children, type = "button", ...rest }: IconButtonProps) {
  const button = (
    <button
      type={type}
      aria-label={label}
      aria-pressed={pressed}
      className={cx(styles.button, styles[size], styles[variant], className)}
      {...rest}
    >
      {children}
    </button>
  );
  // A disabled button gets no pointer events, so a tooltip could never close: skip it.
  return rest.disabled ? button : <Tooltip content={label}>{button}</Tooltip>;
}
