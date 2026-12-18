import { useState } from "react";
import { filesApi } from "@/api/files";
import { parentPath } from "@/apps/files/lib/path";
import { AppIcon, Button, ListGroup, ListRow, SearchField, Sheet, SheetFooter, Spinner } from "@/design";
import { ChevronLeft, Folder } from "@/design/icons";
import { locale, t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import styles from "./Install.module.css";

type Props = { start: string; onChoose: (folder: string) => void; onCancel: () => void };

/** Browse only real folders. Keep the previous grant unchanged until the user confirms. */
export function LibraryPicker({ start, onChoose, onCancel }: Props) {
  const [at, setAt] = useState(start);
  const [query, setQuery] = useState("");
  const listing = useAsync(at, () => filesApi.list(at));
  const diskRoot = /^Volumes(?:\/[^/]+)?$/.test(at);
  const folders = listing.data?.entries.filter((entry) =>
    entry.kind === "dir" && entry.path !== "Users" && entry.path !== "AppData"
    && !/^Volumes\/[^/]+\/LarOS-.+-[a-fA-F0-9]{16}$/.test(entry.path)) ?? [];
  const search = query.trim().toLocaleLowerCase(locale);
  const matches = search ? folders.filter((entry) => entry.name.toLocaleLowerCase(locale).includes(search)) : folders;
  function open(folder: string) {
    setAt(folder);
    setQuery("");
  }
  return (
    <Sheet open onOpenChange={(show) => !show && onCancel()} title={t("apps.store.library.choose")} closeLabel={t("common.close")}>
      <div className={styles.body}>
        <strong className={styles.libraryPath} aria-live="polite">{at || t("files.home")}</strong>
        {folders.length > 12 && (
          <SearchField value={query} onChange={setQuery} placeholder={t("files.search")} clearLabel={t("common.clear")} />
        )}
        <ListGroup>
          {at && <ListRow leading={<ChevronLeft aria-hidden="true" />} title={t("common.back")} onClick={() => open(parentPath(at))} />}
          {listing.loading && <ListRow title={<Spinner size={16} label={t("common.loading")} />} />}
          {listing.failed && <ListRow title={t("common.loadFailed")} trailing={<Button onClick={listing.reload}>{t("common.retry")}</Button>} />}
          {listing.data && matches.length === 0 && <ListRow title={t("apps.store.library.empty")} />}
          {matches.map(({ name, path }) => (
            <ListRow key={path} leading={<AppIcon icon={Folder} tone="blue" size={30} />} title={name} onClick={() => open(path)} />
          ))}
        </ListGroup>
      </div>
      <SheetFooter cancel={t("common.cancel")}>
        <Button variant="primary" disabled={!at || diskRoot || !listing.data || listing.failed || listing.loading} onClick={() => onChoose(at)}>
          {t("apps.store.library.use")}
        </Button>
      </SheetFooter>
    </Sheet>
  );
}
