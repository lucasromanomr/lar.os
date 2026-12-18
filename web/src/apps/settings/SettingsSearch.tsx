import { ListGroup, ListRow, SearchField } from "@/design";
import { t } from "@/i18n";
import type { Destination, Match } from "./settingSearch";
import styles from "./Search.module.css";

export type SearchProps = {
  query: string;
  setQuery: (query: string) => void;
  results: Match[];
  open: (destination: Destination) => void;
};

export function SettingsSearch({ query, setQuery, results, open }: SearchProps) {
  return (
    <SearchField value={query} onChange={setQuery} placeholder={t("settings.search.placeholder")}
      clearLabel={t("common.clear")} onSubmit={() => { if (results[0]) open(results[0]); }} />
  );
}

export function SearchResults({ results, open }: SearchProps) {
  if (!results.length) return <p role="status" className={styles.empty}>{t("settings.search.empty")}</p>;
  return (
    <ListGroup className={styles.results}>
      {results.map((result) => (
        <ListRow key={result.anchor ?? result.pageId} title={<span className={styles.label}>{result.title}</span>} subtitle={result.anchor && result.pageTitle}
          onClick={() => open(result)} />
      ))}
    </ListGroup>
  );
}
