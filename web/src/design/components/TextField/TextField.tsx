import { type ComponentPropsWithRef, type ReactNode, useId } from "react";
import { cx } from "../../lib/cx";
import { touchScreen } from "../../lib/touchFocus";
import styles from "./TextField.module.css";

export type TextFieldProps = ComponentPropsWithRef<"input"> & {
  label: string;
  /** Hides the label visually but keeps it for screen readers. */
  hideLabel?: boolean;
  /** Error text shown under the field; also marks it invalid. */
  error?: string;
  /** Fixed text that completes the value and is announced with the field. */
  suffix?: ReactNode;
};

/** Labelled single-line input. `autoFocus` applies only with a mouse or keyboard: on touch it would raise the keyboard unasked. */
export function TextField({ label, hideLabel, error, suffix, className, id, autoFocus, "aria-describedby": describedBy, ...rest }: TextFieldProps) {
  const autoId = useId();
  const inputId = id ?? autoId;
  const errorId = `${inputId}-error`;
  const suffixId = `${inputId}-suffix`;
  const input = <input
    id={inputId}
    className={cx(styles.input, suffix ? styles.suffixInput : "sq")}
    {...rest}
    autoFocus={autoFocus && !touchScreen()}
    aria-invalid={error ? true : rest["aria-invalid"]}
    aria-describedby={[describedBy, suffix && suffixId, error && errorId].filter(Boolean).join(" ") || undefined}
  />;
  return (
    <div className={cx(styles.field, className)}>
      <label htmlFor={inputId} className={hideLabel ? "sr-only" : styles.label}>
        {label}
      </label>
      {suffix ? <div className={cx(styles.withSuffix, "sq")}>{input}<span id={suffixId}>{suffix}</span></div> : input}
      {error && (
        <p id={errorId} className={styles.error} role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
