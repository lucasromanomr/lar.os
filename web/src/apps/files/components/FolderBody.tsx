import { Clock, FolderOpen, Tag, FolderX, SearchX, TriangleAlert } from "@/design/icons";
import { Button, EmptyState, Spinner } from "@/design";
import { t } from "@/i18n";
import type { Folder } from "../hooks/useFolder";
import { nextSort } from "../lib/sort";
import { ColumnView } from "./columns/ColumnView";
import { FileList } from "./FileList";
import { IconGrid } from "./IconGrid";
import type { EntriesViewProps } from "./entryPress";
import styles from "./FolderView.module.css";

export type FolderBodyProps = Omit<EntriesViewProps, "entries" | "selection" | "selected"> & {
  folder: Folder;
  /** Shown when a sidebar favourite does not exist on disk yet. */
  onCreateMissing?: () => void;
  /** Given where the column view fits (wide panels, real folders); elsewhere it shows as a list. */
  onOpenDir?: (path: string) => void;
};

/** What fills the panel: the items, or a loading / empty / error state. */
export function FolderBody({ folder, onCreateMissing, onOpenDir, ...view }: FolderBodyProps) {
  const { listing, entries } = folder;
  if (listing.status === "error") {
    if (listing.code === "not_found" && onCreateMissing) {
      return <EmptyState icon={FolderX} title={t("files.missing.title")} actions={<Button variant="primary" onClick={onCreateMissing}>{t("files.missing.create")}</Button>} />;
    }
    return <EmptyState icon={TriangleAlert} title={t("files.loadFailed")} actions={<Button onClick={listing.reload}>{t("common.retry")}</Button>} />;
  }
  const searching = folder.deep.active && folder.deep.loading && entries.length === 0;
  if (!listing.items || searching) return <div className={styles.center}><Spinner label={t("common.loading")} /></div>;
  if (entries.length === 0) {
    if (folder.collection?.kind === "recents" && !folder.query) {
      return <EmptyState icon={Clock} title={t("files.recents.empty")} description={t("files.recents.hint")} />;
    }
    if (folder.collection?.kind === "tag" && !folder.query) {
      return <EmptyState icon={Tag} title={t("files.tags.empty")} description={t("files.tags.emptyHint")} />;
    }
    return folder.query ? (
      <EmptyState icon={SearchX} title={t("files.noResults", { query: folder.query })} />
    ) : (
      <EmptyState icon={FolderOpen} title={t("files.empty.title")} description={t("files.empty.hint")} />
    );
  }
  const props = { ...view, entries, selection: folder.selection, selected: folder.selected };
  // Results from many folders read best as a list that names each folder, as in Finder.
  if ((folder.deep.active && folder.deep.entries) || folder.collection?.kind === "tag") {
    return <FileList {...props} sort={folder.sort} onSort={(key) => folder.setSort(nextSort(folder.sort, key))} searchBase={folder.path} />;
  }
  if (folder.view === "icons") return <IconGrid {...props} />;
  if (folder.view === "columns" && onOpenDir && !folder.collection) {
    return <ColumnView {...props} path={folder.path} sort={folder.sort} onOpenDir={onOpenDir} />;
  }
  return (
    <FileList {...props} sort={folder.sort} onSort={(key) => folder.setSort(nextSort(folder.sort, key))} />
  );
}
