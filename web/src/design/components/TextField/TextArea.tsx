import { type TextareaHTMLAttributes, useId } from "react";
import { cx } from "../../lib/cx";
import { touchScreen } from "../../lib/touchFocus";
import styles from "./TextField.module.css";

export type TextAreaProps = TextareaHTMLAttributes<HTMLTextAreaElement> & {
  label: string;
  /** Hides the label visually but keeps it for screen readers. */
  hideLabel?: boolean;
  /** Error text shown under the field; also marks it invalid. */
  error?: string;
  /** Monospaced text, for code such as a Compose file. */
  code?: boolean;
};

/** Labelled multi-line input that the person can resize vertically. */
export function TextArea({ label, hideLabel, error, code, className, id, autoFocus, rows = 6, "aria-describedby": describedBy, ...rest }: TextAreaProps) {
  const autoId = useId();
  const inputId = id ?? autoId;
  const errorId = `${inputId}-error`;
  return (
    <div className={cx(styles.field, className)}>
      <label htmlFor={inputId} className={hideLabel ? "sr-only" : styles.label}>
        {label}
      </label>
      <textarea
        id={inputId}
        rows={rows}
        className={cx(styles.input, styles.area, code && styles.code, "sq")}
        {...rest}
        autoFocus={autoFocus && !touchScreen()}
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
