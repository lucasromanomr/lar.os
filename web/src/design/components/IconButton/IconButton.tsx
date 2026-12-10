import type { ButtonHTMLAttributes, ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./IconButton.module.css";

export type IconButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  /** Accessible name; also shown as the native tooltip. */
  label: string;
  children: ReactNode;
  size?: "sm" | "md" | "lg";
  /** filled = grey circle (window controls, toolbars), ghost = no fill until hover, accent = primary. */
  variant?: "filled" | "ghost" | "accent";
  /** Pressed state for toggles (sidebar, view mode). */
  pressed?: boolean;
};

/** Round icon-only button. Always has an accessible label. */
export function IconButton({ label, size = "md", variant = "filled", pressed, className, children, type = "button", ...rest }: IconButtonProps) {
  return (
    <button
      type={type}
      aria-label={label}
      title={label}
      aria-pressed={pressed}
      className={cx(styles.button, styles[size], styles[variant], className)}
      {...rest}
    >
      {children}
    </button>
  );
}
