import { Search, X } from "../../icons";
import { useRef } from "react";
import { cx } from "../../lib/cx";
import { touchScreen } from "../../lib/touchFocus";
import styles from "./TextField.module.css";

export type SearchFieldProps = {
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
  /** Label of the clear button. */
  clearLabel: string;
  autoFocus?: boolean;
  className?: string;
};

/** Rounded search input with a magnifier and a clear button once something is typed. */
export function SearchField({ value, onChange, placeholder, clearLabel, autoFocus, className }: SearchFieldProps) {
  const input = useRef<HTMLInputElement>(null);
  // The clear button unmounts once the value is empty, so focus moves back to the input first.
  const clear = () => {
    input.current?.focus();
    onChange("");
  };
  return (
    <div className={cx(styles.search, className)}>
      <Search className={styles.searchIcon} aria-hidden="true" />
      <input
        ref={input}
        type="search"
        className={styles.searchInput}
        value={value}
        placeholder={placeholder}
        aria-label={placeholder}
        autoFocus={autoFocus && !touchScreen()}
        onChange={(event) => onChange(event.currentTarget.value)}
        onKeyDown={(event) => event.key === "Escape" && value && (event.stopPropagation(), onChange(""))}
      />
      {value && (
        <button type="button" className={styles.clear} aria-label={clearLabel} onClick={clear}>
          <X aria-hidden="true" />
        </button>
      )}
    </div>
  );
}
