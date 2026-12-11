import { Layers, Plus } from "@/design/icons";
import { useState } from "react";
import { storeApi, type StoreSourceDto } from "@/api/apps";
import { apiErrorText } from "@/api/errorKey";
import { AppIcon, Button, ListGroup, ListRow, Spinner } from "@/design";
import { t } from "@/i18n";
import { AddSourceDialog } from "./AddSourceDialog";
import { SourceRow } from "./SourceRow";
import { SUGGESTED, notAdded, type SuggestedSource } from "./suggestions";
import storeStyles from "../Store.module.css";
import styles from "./Sources.module.css";

type Props = { sources: readonly StoreSourceDto[] | undefined; onChanged: () => void };

/** Where the store reads apps from: each source with its switch, community suggestions and Add. */
export function SourcesPage({ sources, onChanged }: Props) {
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (!sources) return <Spinner label={t("common.loading")} className={styles.spinner} />;
  const suggestions = notAdded(SUGGESTED, sources.map((s) => s.url));
  const changed = () => (setError(null), onChanged());
  return (
    <div className={storeStyles.page}>
      <ListGroup footer={error ?? t("apps.store.sources.footer")}>
        {sources.map((s) => (
          <SourceRow key={s.id} source={s} onChanged={changed} onError={setError} />
        ))}
      </ListGroup>
      <div>
        <Button icon={<Plus aria-hidden="true" />} onClick={() => setAdding(true)}>
          {t("apps.store.sources.addTitle")}
        </Button>
      </div>
      {suggestions.length > 0 && (
        <ListGroup title={t("apps.store.sources.suggested")}>
          {suggestions.map((s) => (
            <Suggestion key={s.url} suggestion={s} onAdded={changed} onError={setError} />
          ))}
        </ListGroup>
      )}
      <AddSourceDialog open={adding} onOpenChange={setAdding} onAdded={changed} />
    </div>
  );
}

function Suggestion({ suggestion, onAdded, onError }: { suggestion: SuggestedSource; onAdded: () => void; onError: (text: string) => void }) {
  const [busy, setBusy] = useState(false);
  const add = () => {
    setBusy(true);
    storeApi.addSource(suggestion.name, suggestion.url).then(
      () => (setBusy(false), onAdded()),
      (e: unknown) => (setBusy(false), onError(apiErrorText(e, {}, "apps.store.sources.failed"))),
    );
  };
  return (
    <ListRow
      leading={<AppIcon icon={Layers} tone="graphite" size={32} />}
      title={suggestion.name}
      subtitle={t(suggestion.about)}
      trailing={
        busy ? (
          <Spinner label={t("apps.store.sources.reading")} />
        ) : (
          <Button size="sm" variant="primary" onClick={add}>
            {t("apps.store.sources.add")}
          </Button>
        )
      }
    />
  );
}
