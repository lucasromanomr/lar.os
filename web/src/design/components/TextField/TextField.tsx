import { type InputHTMLAttributes, useId } from "react";
import { cx } from "../../lib/cx";
import styles from "./TextField.module.css";

export type TextFieldProps = InputHTMLAttributes<HTMLInputElement> & {
  label: string;
  /** Hides the label visually but keeps it for screen readers. */
  hideLabel?: boolean;
  /** Error text shown under the field; also marks it invalid. */
  error?: string;
};

/** Labelled single-line input. */
export function TextField({ label, hideLabel, error, className, id, "aria-describedby": describedBy, ...rest }: TextFieldProps) {
  const autoId = useId();
  const inputId = id ?? autoId;
  const errorId = `${inputId}-error`;
  return (
    <div className={cx(styles.field, className)}>
      <label htmlFor={inputId} className={hideLabel ? "sr-only" : styles.label}>
        {label}
      </label>
      <input
        id={inputId}
        className={cx(styles.input, "sq")}
        {...rest}
        // After the forwarded props, so an error always stays linked and marked.
        aria-invalid={error ? true : rest["aria-invalid"]}
        aria-describedby={[describedBy, error && errorId].filter(Boolean).join(" ") || undefined}
      />
      {error && (
        <p id={errorId} className={styles.error}>
          {error}
        </p>
      )}
    </div>
  );
}
