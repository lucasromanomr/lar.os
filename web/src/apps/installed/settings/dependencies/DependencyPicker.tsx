import { useState } from "react";
import { storeApi, type AppDto } from "@/api/apps";
import { Button, ListGroup, ListRow, SearchField, Select } from "@/design";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { useDebounced } from "@/lib/useDebounced";
import styles from "./Dependencies.module.css";

type Props = {
  installed: AppDto[];
  exclude: Set<string>;
  onAdd: (id: string) => void;
  disabled: boolean;
};

/** The Store only supplies choices. Adding a row never runs an installer. */
export function DependencyPicker({ installed, exclude, disabled, onAdd }: Props) {
  const [search, setSearch] = useState("");
  const term = useDebounced(search.trim(), 300);
  const store = useAsync(term, () => term.length >= 2 ? storeApi.apps({ q: term }) : Promise.resolve([]));
  const choices = installed.filter((app) => !exclude.has(app.id));
  const visible = term.length >= 2 && term === search.trim();
  const candidates = store.data?.filter((app) => app.runsHere && !exclude.has(app.id) && !installed.some((a) => a.id === app.id)).slice(0, 6);
  return (
    <div className={styles.fields}>
      {choices.length > 0 && (
        <Select
          label={t("installed.dependencies.installed")}
          value=""
          disabled={disabled}
          options={[
            { value: "", label: t("installed.dependencies.choose") },
            ...choices.map((app) => ({ value: app.id, label: `${app.name} · ${app.id}` })),
          ]}
          onChange={(id) => { if (id) onAdd(id); }}
        />
      )}
      <SearchField value={search} onChange={setSearch} placeholder={t("installed.dependencies.search")} clearLabel={t("common.clear")} />
      {visible && (
        <div role="status">
          {store.loading && t("common.loading")}
          {store.failed && t("common.loadFailed")}
          {candidates?.length === 0 && t("installed.dependencies.noMatches")}
          {candidates && candidates.length > 0 && (
            <ListGroup>
              {candidates.map((app) => (
                <ListRow
                  key={app.id} title={app.name} subtitle={app.id}
                  trailing={
                    <Button size="sm" disabled={disabled} onClick={() => { onAdd(app.id); setSearch(""); }}>
                      {t("installed.dependencies.add")}
                    </Button>
                  }
                />
              ))}
            </ListGroup>
          )}
        </div>
      )}
    </div>
  );
}
