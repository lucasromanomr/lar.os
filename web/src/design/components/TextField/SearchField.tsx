import { Search, X } from "lucide-react";
import { cx } from "../../lib/cx";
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
  return (
    <div className={cx(styles.search, className)}>
      <Search className={styles.searchIcon} aria-hidden="true" />
      <input
        type="search"
        className={styles.searchInput}
        value={value}
        placeholder={placeholder}
        aria-label={placeholder}
        autoFocus={autoFocus}
        onChange={(event) => onChange(event.currentTarget.value)}
        onKeyDown={(event) => event.key === "Escape" && value && (event.stopPropagation(), onChange(""))}
      />
      {value && (
        <button type="button" className={styles.clear} aria-label={clearLabel} onClick={() => onChange("")}>
          <X aria-hidden="true" />
        </button>
      )}
    </div>
  );
}
