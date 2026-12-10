import { ChevronsUpDown } from "lucide-react";
import { useId } from "react";
import { cx } from "../../lib/cx";
import styles from "./Select.module.css";

export type SelectOption<T extends string> = { value: T; label: string };

export type SelectProps<T extends string> = {
  options: ReadonlyArray<SelectOption<T>>;
  value: T;
  onChange: (value: T) => void;
  label: string;
  /** Hides the label visually but keeps it for screen readers (a row title already says it). */
  hideLabel?: boolean;
  disabled?: boolean;
  className?: string;
};

/**
 * Pop-up button for picking one of many values (time zone, weekday, currency). A native
 * `<select>` underneath, so long lists scroll, type-ahead works and phones show their own picker.
 */
export function Select<T extends string>({ options, value, onChange, label, hideLabel, disabled, className }: SelectProps<T>) {
  const id = useId();
  return (
    <div className={cx(styles.field, className)}>
      <label htmlFor={id} className={hideLabel ? "sr-only" : styles.label}>{label}</label>
      <span className={styles.wrap}>
        <select
          id={id}
          className={cx(styles.select, "sq")}
          value={value}
          disabled={disabled}
          onChange={(event) => {
            const next = options.find((o) => o.value === event.target.value);
            if (next) onChange(next.value);
          }}
        >
          {options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
        </select>
        <ChevronsUpDown className={styles.icon} aria-hidden="true" />
      </span>
    </div>
  );
}
