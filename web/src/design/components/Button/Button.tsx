import type { AnchorHTMLAttributes, ButtonHTMLAttributes, ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Button.module.css";

export type ButtonVariant = "primary" | "secondary" | "plain" | "danger";
export type ButtonSize = "sm" | "md" | "lg";

type ButtonAppearance = {
  /** primary = filled accent, secondary = grey fill, plain = text only, danger = red text on fill. */
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** Glyph before the label (an icon from @/design/icons). */
  icon?: ReactNode;
};

export type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & ButtonAppearance;
export type LinkButtonProps = AnchorHTMLAttributes<HTMLAnchorElement> & ButtonAppearance & { href: string };

/** A navigational action with the same sizing and focus treatment as a button. */
export function LinkButton({ variant = "secondary", size = "md", icon, className, children, ...rest }: LinkButtonProps) {
  return (
    <a className={cx(styles.button, styles[variant], styles[size], className)} {...rest}>
      {icon}
      <span>{children}</span>
    </a>
  );
}

/** Text button with an optional leading icon. */
export function Button({ variant = "secondary", size = "md", icon, className, children, type = "button", ...rest }: ButtonProps) {
  return (
    <button type={type} className={cx(styles.button, styles[variant], styles[size], className)} {...rest}>
      {icon}
      {children !== undefined && <span>{children}</span>}
    </button>
  );
}
