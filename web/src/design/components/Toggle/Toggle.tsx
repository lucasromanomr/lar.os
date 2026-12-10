import { cx } from "../../lib/cx";
import styles from "./Toggle.module.css";

export type ToggleProps = {
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** Accessible name; the visible label usually sits in the row next to it. */
  label: string;
  disabled?: boolean;
  className?: string;
};

/** On/off switch, the iOS/macOS style. Uses role="switch" on a native checkbox. */
export function Toggle({ checked, onChange, label, disabled, className }: ToggleProps) {
  return (
    <input
      type="checkbox"
      role="switch"
      aria-label={label}
      className={cx(styles.toggle, className)}
      checked={checked}
      aria-checked={checked}
      disabled={disabled}
      onChange={(event) => onChange(event.currentTarget.checked)}
    />
  );
}
