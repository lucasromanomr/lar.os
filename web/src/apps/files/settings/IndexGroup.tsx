import { useEffect, useState } from "react";
import { RefreshCw, Search } from "@/design/icons";
import { AppIcon, Button, ListGroup, ListRow, Toggle } from "@/design";
import { ApiError } from "@/api/client";
import { type FileIndex, filesApi } from "@/api/files";
import { t } from "@/i18n";
import { indexStatus } from "./indexStatus";

/** How often the status is read again while a pass runs. */
const POLL_MS = 5000;

/**
 * Settings › Files: the search index. On, searches answer at once from the server's index,
 * which a background pass keeps up to date; off, they look through the folders each time.
 */
export function IndexGroup() {
  const [index, setIndex] = useState<FileIndex | null>(null);
  const [busy, setBusy] = useState(false);
  // Members may not see the index (it covers every user's files): the group stays hidden.
  const [hidden, setHidden] = useState(false);
  const working = index !== null && index.enabled && (index.activity !== "idle" || !index.ready);
  useEffect(() => {
    let live = true;
    const load = () => filesApi.index().then((value) => live && setIndex(value), (error: unknown) => live && error instanceof ApiError && error.status === 403 && setHidden(true));
    void load();
    const timer = working ? setInterval(load, POLL_MS) : undefined;
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [working]);

  const change = (enabled: boolean) => {
    setBusy(true);
    filesApi.setIndex(enabled).then(setIndex, () => undefined).finally(() => setBusy(false));
  };
  const refresh = () => {
    setBusy(true);
    filesApi.refreshIndex().then(() => filesApi.index()).then(setIndex, () => undefined).finally(() => setBusy(false));
  };
  if (hidden) return null;
  const title = t("files.prefs.index");
  return (
    <ListGroup anchor="files.prefs.search" title={t("files.prefs.search")} footer={t("files.prefs.index.footer")}>
      <ListRow leading={<AppIcon icon={Search} tone="blue" size={30} />} title={title} subtitle={index ? indexStatus(index) : t("files.prefs.checking")}
        trailing={<Toggle label={title} checked={index?.enabled ?? false} disabled={!index || busy} onChange={change} />} />
      {index?.enabled && (
        <ListRow leading={<AppIcon icon={RefreshCw} tone="graphite" size={30} />} title={t("files.prefs.index.refresh")}
          trailing={<Button size="sm" disabled={busy || index.activity !== "idle"} onClick={refresh}>{t("files.prefs.index.refreshButton")}</Button>} />
      )}
    </ListGroup>
  );
}
