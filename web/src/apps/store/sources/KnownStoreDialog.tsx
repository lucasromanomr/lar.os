import { useState } from "react";
import { storeApi } from "@/api/apps";
import { apiErrorText } from "@/api/errorKey";
import { Button, Dialog, Spinner } from "@/design";
import { t } from "@/i18n";
import type { KnownStore } from "./knownStores";
import styles from "./Sources.module.css";

type Props = { store: KnownStore | null; added: boolean; onClose: () => void; onAdded: () => void };

/** Detail sheet of a known store: what it is, who keeps it, its layout, size and links, and Add. */
export function KnownStoreDialog({ store, added, onClose, onAdded }: Props) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const close = () => {
    if (busy) return;
    setError(null);
    onClose();
  };
  const add = (s: KnownStore) => {
    setBusy(true);
    setError(null);
    storeApi.addSource(s.name, s.url).then(
      () => (setBusy(false), onClose(), onAdded()),
      (e: unknown) => (setBusy(false), setError(apiErrorText(e, {}, "apps.store.sources.failed"))),
    );
  };
  return (
    <Dialog
      open={store !== null}
      onOpenChange={(open) => !open && close()}
      title={store?.name ?? ""}
      description={store ? t(store.about) : undefined}
      actions={
        <>
          <Button disabled={busy} onClick={close}>{t("common.close")}</Button>
          {store && !added && (
            <Button variant="primary" disabled={busy} onClick={() => add(store)}>
              {t("apps.store.sources.add")}
            </Button>
          )}
        </>
      }
    >
      {store && (
        <div className={styles.details}>
          <p>{t(store.details)}</p>
          <dl className={styles.facts}>
            <Fact label={t("apps.store.known.maintainer")} value={store.maintainer} />
            <Fact label={t("apps.store.known.layout")} value={t(`apps.store.known.layout.${store.layout}`)} />
            {store.apps && <Fact label={t("apps.store.known.apps")} value={store.apps} />}
            <Fact label={t("apps.store.known.website")} value={<a href={store.website} target="_blank" rel="noreferrer">{hostPath(store.website)}</a>} />
            <Fact label={t("apps.store.sources.url")} value={<code className={styles.url}>{store.url}</code>} />
          </dl>
          {store.notes && <p className={styles.notes}>{t(store.notes)}</p>}
          {added && <p className={styles.notes}>{t("apps.store.known.added")}</p>}
          {busy && <Spinner label={t("apps.store.sources.reading")} />}
          {error && <p className={styles.error} role="alert">{error}</p>}
        </div>
      )}
    </Dialog>
  );
}

function Fact({ label, value }: { label: string; value: React.ReactNode }) {
  return (
    <div className={styles.fact}>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}

/** `https://github.com/a/b` as `github.com/a/b`, for a short link text. */
export function hostPath(url: string): string {
  return url.replace(/^https:\/\//, "").replace(/\/$/, "");
}
