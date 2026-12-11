import { Layers, Plus } from "@/design/icons";
import { useState } from "react";
import type { StoreSourceDto } from "@/api/apps";
import { AppIcon, Badge, Button, ListGroup, ListRow, Spinner } from "@/design";
import { t } from "@/i18n";
import { AddSourceDialog } from "./AddSourceDialog";
import { SourceRow } from "./SourceRow";
import { KnownStoreDialog } from "./KnownStoreDialog";
import { KNOWN_STORES, isAdded, type KnownStore } from "./knownStores";
import storeStyles from "../Store.module.css";
import styles from "./Sources.module.css";

type Props = { sources: readonly StoreSourceDto[] | undefined; onChanged: () => void };

/** Where the store reads apps from: each source with its switch, Add, and the well-known stores to add. */
export function SourcesPage({ sources, onChanged }: Props) {
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<KnownStore | null>(null);
  if (!sources) return <Spinner label={t("common.loading")} className={styles.spinner} />;
  const urls = sources.map((s) => s.url);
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
      <ListGroup title={t("apps.store.known")} footer={t("apps.store.known.footer")}>
        {KNOWN_STORES.map((s) => (
          <ListRow
            key={s.id}
            leading={<AppIcon icon={Layers} tone="graphite" size={32} />}
            title={
              <span className={styles.title}>
                {s.name}
                <Badge>{t(`apps.store.known.layout.${s.layout}`)}</Badge>
              </span>
            }
            subtitle={t(s.about)}
            trailing={isAdded(s, urls) ? <span className={styles.added}>{t("apps.store.known.addedShort")}</span> : undefined}
            onClick={() => setOpen(s)}
          />
        ))}
      </ListGroup>
      <KnownStoreDialog store={open} added={open !== null && isAdded(open, urls)} onClose={() => setOpen(null)} onAdded={changed} />
      <AddSourceDialog open={adding} onOpenChange={setAdding} onAdded={changed} />
    </div>
  );
}
