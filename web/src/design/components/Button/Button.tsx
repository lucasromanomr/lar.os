import type { ButtonHTMLAttributes, ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Button.module.css";

export type ButtonVariant = "primary" | "secondary" | "plain" | "danger";
export type ButtonSize = "sm" | "md" | "lg";

export type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  /** primary = filled accent, secondary = grey fill, plain = text only, danger = red text on fill. */
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** Glyph before the label (an icon from @/design/icons). */
  icon?: ReactNode;
};

/** Text button with an optional leading icon. Pill-shaped, like macOS toolbar buttons. */
export function Button({ variant = "secondary", size = "md", icon, className, children, type = "button", ...rest }: ButtonProps) {
  return (
    <button type={type} className={cx(styles.button, styles[variant], styles[size], className)} {...rest}>
      {icon}
      {children !== undefined && <span>{children}</span>}
    </button>
  );
}
