import { Button, Segmented, Select, Spinner } from "@/design";
import { t } from "@/i18n";
import type { Folder } from "../../hooks/useFolder";
import { DEFAULT_FILTERS, hasFilters, type SearchDate, type SearchFilters, type SearchKind, type SearchScope, type SearchSize } from "../../lib/search";
import styles from "./SearchBar.module.css";

const KINDS: SearchKind[] = ["any", "folder", "image", "video", "audio", "document", "archive"];
const SIZES: SearchSize[] = ["any", "10mb", "100mb", "1gb"];
const DATES: SearchDate[] = ["any", "1", "7", "30", "365"];

/** Scope and filters of a search, under the toolbar while something is typed in the search field. */
export function SearchBar({ folder }: { folder: Folder }) {
  const { filters, setFilters, deep } = folder;
  const set = (change: Partial<SearchFilters>) => setFilters({ ...filters, ...change });
  const scopes = (["folder", "subfolders"] as SearchScope[]).map((value) => ({ value, label: t(`files.searchScope.${value}`) }));
  return (
    <div className={`${styles.bar} enter`} role="group" aria-label={t("files.searchOptions")}>
      <Segmented options={scopes} value={filters.scope} onChange={(scope) => set({ scope })} label={t("files.searchScope.label")} />
      {filters.scope === "subfolders" && (
        <>
          <Select className={styles.filter} hideLabel label={t("files.searchKind.label")} value={filters.kind} onChange={(kind) => set({ kind })}
            options={KINDS.map((value) => ({ value, label: t(`files.searchKind.${value}`) }))} />
          <Select className={styles.filter} hideLabel label={t("files.searchSize.label")} value={filters.size} onChange={(size) => set({ size })}
            options={SIZES.map((value) => ({ value, label: t(`files.searchSize.${value}`) }))} />
          <Select className={styles.filter} hideLabel label={t("files.searchDate.label")} value={filters.date} onChange={(date) => set({ date })}
            options={DATES.map((value) => ({ value, label: t(`files.searchDate.${value}`) }))} />
          {hasFilters(filters) && (
            <Button variant="plain" size="sm" onClick={() => setFilters({ ...DEFAULT_FILTERS, scope: filters.scope })}>{t("files.searchReset")}</Button>
          )}
        </>
      )}
      <span className={styles.status} aria-live="polite">
        {deep.loading ? (
          <><Spinner size={14} label={t("files.searching")} />{t("files.searching")}</>
        ) : deep.failed ? (
          t("files.searchFailed")
        ) : deep.truncated ? (
          t("files.searchTruncated")
        ) : null}
      </span>
    </div>
  );
}
