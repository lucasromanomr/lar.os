import { useState, type ReactNode } from "react";
import { Button, ContextMenuArea, Dialog, TextArea, SearchField, useMediaQuery } from "@/design";
import { filesApi } from "@/api/files";
import type { NewImport } from "@/api/imports";
import { t } from "@/i18n";
import { useEntryHandlers } from "../hooks/useEntryHandlers";
import { useEntryOps } from "../hooks/useEntryOps";
import { useFileActions } from "../hooks/useFileActions";
import { useFolder, type Collection } from "../hooks/useFolder";
import type { Reveal } from "../hooks/useReveal";
import { clearRecents } from "../hooks/useRecents";
import { useLoadTags } from "../hooks/useTags";
import { folderKeyHandler } from "../hooks/useFolderKeys";
import type { HistoryNav } from "../hooks/useHistoryNav";
import { isReadOnlyPath } from "@/api/spaces";
import { canImportFrom } from "../lib/imports";
import { readOnlyHandlers } from "../lib/readOnly";
import { selectionSummary } from "../lib/selection";
import { countText } from "../lib/messages";
import { isFavorite } from "../lib/places";
import { EntrySheets } from "./EntrySheets";
import { canConfigureRules } from "./uploadTags/rules";
import { UploadTagsSheet } from "./uploadTags/UploadTagsSheet";
import { FolderActions } from "./FolderActions";
import type { DropInto } from "../hooks/useDropInto";
import { FolderBody } from "./FolderBody";
import { backgroundItems } from "./folderMenus";
import { MediaViewer } from "./media/MediaViewer";
import { ImportDialog } from "./imports/ImportDialog";
import { NameDialog } from "./NameDialog";
import { TrashConfirm } from "./TrashConfirm";
import { Notice } from "./Notice";
import { PathTitle } from "./PathTitle";
import { SearchBar } from "./search/SearchBar";
import { TagsDialog } from "./tags/TagsDialog";
import { Toolbar } from "./Toolbar";
import styles from "./FolderView.module.css";

export type FolderViewProps = {
  path: string;
  title: string;
  nav: HistoryNav;
  /** Bumped by the app when an upload into this folder finishes. */
  refreshKey: number;
  /** Small panel: controls fold into a menu and search moves to its own row. */
  compact: boolean;
  leading: ReactNode;
  onPickFiles: () => void;
  /** Opens the folder picker; absent where uploads make no sense. */
  onPickFolder?: () => void;
  onStartImport: (request: NewImport) => Promise<void>;
  notice: string | null;
  onNotice: (text: string | null) => void;
  /** Folders in the view accept items dragged inside Files. */
  drop: DropInto;
  /** The panel is wide enough for the column view (not a phone-sized window). */
  roomForColumns?: boolean;
  /** Shows Recents or a tag colour, gathered from many folders, instead of the folder at `path`. */
  collection?: Collection;
  /** An item the global search found in this folder: selected and scrolled into view. */
  reveal?: Reveal;
};

/** One open folder: toolbar, items, menus, dialogs and the photo and video viewers. */
export function FolderView({ path, title, nav, refreshKey, compact, leading, onPickFiles, onPickFolder, onStartImport, notice, onNotice, drop, collection, reveal, roomForColumns = false }: FolderViewProps) {
  const folder = useFolder(path, refreshKey, collection, reveal);
  useLoadTags(folder.entries, folder.listing.items);
  // Search results come from the server too: changes made to them reload both.
  const reload = () => {
    folder.listing.reload();
    if (folder.deep.active) folder.deep.reload();
  };
  const actions = useFileActions(path, reload, onNotice);
  const ops = useEntryOps(path, reload, onNotice);
  const tapOpens = useMediaQuery("(pointer: coarse)");
  const entry = useEntryHandlers(folder.entries, nav, actions, ops, onNotice);
  const readOnly = isReadOnlyPath(path);
  const handlers = readOnly ? readOnlyHandlers(entry.handlers) : entry.handlers;
  const { sheet, setSheet, preview, setPreview, tagging, setTagging, canPaste } = entry;
  const [editingRules, setEditingRules] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);

  const recents = collection?.kind === "recents";
  // Columns need room; phone-sized panels and gathered views (Recents, tags) show the list instead.
  const columnsFit = roomForColumns && !collection;
  // The column strip stays mounted across folders so it can slide instead of fading in again.
  const columns = columnsFit && folder.view === "columns";
  const background = readOnly ? { onRefresh: folder.listing.reload } : collection ? { onRefresh: folder.listing.reload, onClearRecents: recents ? clearRecents : undefined } : { onNewFolder: () => actions.setDialog({ mode: "newFolder" }), onNewText: () => actions.setDialog({ mode: "newText" }), onUpload: onPickFiles, onUploadFolder: onPickFolder, onRefresh: folder.listing.reload,
    onUploadTags: canConfigureRules(path) ? () => setEditingRules(path) : undefined,
    onImport: canImportFrom(path) ? () => setImporting(true) : undefined, onPaste: canPaste ? () => void ops.paste() : undefined };
  const { selection, selected, total } = folder;
  const narrow = compact || tapOpens;
  const shown = folder.deep.active && folder.deep.entries ? folder.entries.length : total;
  const counted = selected.length || selection.selecting ? selectionSummary(selected, folder.entries.length, narrow) : countText(shown);
  const subtitle = ops.busy ?? entry.paths.copied ?? counted;
  const createMissing = isFavorite(path) && path ? () => void filesApi.mkdir(path).then(folder.listing.reload, () => onNotice(t("files.error.generic"))) : undefined;

  return (
    <>
      <Toolbar
        leading={leading}
        title={<PathTitle path={path} title={title} nav={nav} />}
        subtitle={folder.listing.items ? subtitle : undefined}
        actions={<FolderActions folder={folder} entries={handlers} narrow={narrow} columnsFit={columnsFit} {...background} />}
        below={narrow || folder.query ? (
          <>
            {narrow && <SearchField value={folder.query} onChange={folder.setQuery} placeholder={t("files.search")} clearLabel={t("files.clearSearch")} />}
            {folder.query && !collection && <SearchBar folder={folder} />}
          </>
        ) : undefined}
      />
      <ContextMenuArea items={backgroundItems(background)}>
        {/* The region only catches clicks on empty space and shortcuts bubbling up from its item buttons. */}
        {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/no-noninteractive-tabindex */}
        <section key={columns ? "columns" : path} className={`${styles.content} enter`} tabIndex={0} aria-label={title} onClick={selection.clear} onKeyDown={folderKeyHandler({ path, selected, nav, handlers, paste: "onPaste" in background ? background.onPaste : undefined })}>
          <FolderBody folder={folder} tapOpens={tapOpens} handlers={handlers} leaving={actions.leaving} drop={drop} onCreateMissing={createMissing} onOpenDir={columnsFit ? (to) => nav.go({ kind: "dir", path: to }) : undefined} />
        </section>
      </ContextMenuArea>
      {entry.paths.manual && (
        <Dialog open onOpenChange={entry.paths.dismiss} title={t("files.selection.paths")} description={t("files.selection.manual")}
          actions={<Button variant="primary" onClick={entry.paths.dismiss}>{t("common.close")}</Button>}>
          <TextArea label={t("files.selection.paths")} hideLabel readOnly value={entry.paths.manual} onFocus={(event) => event.currentTarget.select()} />
        </Dialog>
      )}
      {notice && <Notice text={notice} onDismiss={() => onNotice(null)} />}
      {actions.confirmTrash && <TrashConfirm {...actions.confirmTrash} />}
      {actions.dialog && <NameDialog state={actions.dialog} onClose={() => actions.setDialog(null)} onSubmit={actions.submitName} />}
      {tagging && <TagsDialog entries={tagging} onClose={() => setTagging(null)} onError={onNotice} />}
      <EntrySheets sheet={sheet ?? (actions.created && { kind: "text", entry: actions.created })} handlers={handlers}
        onClose={() => { setSheet(null); actions.clearCreated(); }} onSaved={folder.listing.reload} />
      {editingRules !== null && <UploadTagsSheet path={editingRules} onClose={() => setEditingRules(null)}
        onSaved={() => { setEditingRules(null); onNotice(t("files.autoTags.saved")); }} />}
      {importing && <ImportDialog source={path} sourceName={title} onStart={onStartImport} onClose={() => setImporting(false)} />}
      <MediaViewer entries={folder.entries} path={preview} onPath={setPreview} onDownload={(e) => actions.download([e])} />
    </>
  );
}
