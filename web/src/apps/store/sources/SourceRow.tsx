import { SELECTION, sourceName } from "../selection";
import { Layers, Trash2 } from "@/design/icons";
import { useState } from "react";
import { storeApi, type StoreSourceDto } from "@/api/apps";
import { apiErrorText } from "@/api/errorKey";
import { AppIcon, Badge, Button, Dialog, IconButton, ListRow, Toggle } from "@/design";
import { t } from "@/i18n";
import styles from "./Sources.module.css";

type Props = { source: StoreSourceDto; onChanged: () => void; onError: (text: string) => void };

/** One source: name, address and app count, an on/off switch and, for added stores, Remove. */
export function SourceRow({ source, onChanged, onError }: Props) {
  const [busy, setBusy] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const run = (call: () => Promise<unknown>) => {
    setBusy(true);
    call().then(
      () => (setBusy(false), onChanged()),
      (e: unknown) => (setBusy(false), onError(apiErrorText(e, {}, "apps.store.sources.failed"))),
    );
  };
  const name = sourceName(source);
  if (source.id === SELECTION) {
    return (
      <ListRow leading={<AppIcon icon={Layers} tone="indigo" size={32} />} title={name}
        subtitle={t("apps.store.selection.included", { count: source.appCount })} />
    );
  }
  const host = hostOf(source.url);
  return (
    <ListRow
      leading={<AppIcon icon={Layers} tone={source.builtin ? "blue" : "graphite"} size={32} />}
      title={
        <span className={styles.title}>
          {name}
          {!source.builtin && <Badge>{t("apps.store.sources.thirdParty")}</Badge>}
          {source.kind === "umbrel" && <Badge>{t("apps.store.sources.umbrel")}</Badge>}
          {source.kind === "runtipi" && <Badge>{t("apps.store.sources.runtipiKind")}</Badge>}
        </span>
      }
      subtitle={source.enabled ? t("apps.store.sources.count", { count: source.appCount, host }) : t("apps.store.sources.off", { host })}
      trailing={
        <span className={styles.actions}>
          {!source.builtin && (
            <IconButton label={t("apps.store.sources.remove")} variant="ghost" disabled={busy} onClick={() => setConfirming(true)}>
              <Trash2 aria-hidden="true" />
            </IconButton>
          )}
          <Toggle label={t("apps.store.sources.enabled", { name })} checked={source.enabled} disabled={busy} onChange={(on) => run(() => storeApi.setSourceEnabled(source.id, on))} />
          <Dialog
            open={confirming}
            onOpenChange={setConfirming}
            title={t("apps.store.sources.removeTitle", { name })}
            description={t("apps.store.sources.removeHint")}
            actions={
              <>
                <Button onClick={() => setConfirming(false)}>{t("common.cancel")}</Button>
                <Button variant="danger" onClick={() => (setConfirming(false), run(() => storeApi.removeSource(source.id)))}>
                  {t("apps.store.sources.remove")}
                </Button>
              </>
            }
          />
        </span>
      }
    />
  );
}

/** The host of an address, for a short subtitle; the address itself when it does not parse. */
export function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}
