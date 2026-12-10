import { useMemo, useState, type ReactNode } from "react";
import { ContextMenuArea, SearchField, useMediaQuery } from "@/design";
import { filesApi, type FileEntry } from "@/api/files";
import type { NewImport } from "@/api/imports";
import { t } from "@/i18n";
import { playAudio } from "@/shell/common/player";
import { useFileActions } from "../hooks/useFileActions";
import { useFolder } from "../hooks/useFolder";
import { folderKeyHandler } from "../hooks/useFolderKeys";
import type { HistoryNav } from "../hooks/useHistoryNav";
import { isAudio, isPreviewable } from "../lib/fileType";
import { canImportFrom } from "../lib/imports";
import { countText } from "../lib/messages";
import { isFavorite } from "../lib/places";
import type { EntryHandlers } from "./entryMenu";
import { FolderActions } from "./FolderActions";
import { FolderBody } from "./FolderBody";
import { backgroundItems } from "./folderMenus";
import { ImagePreview } from "./ImagePreview";
import { ImportDialog } from "./imports/ImportDialog";
import { NameDialog } from "./NameDialog";
import { Notice } from "./Notice";
import { PathTitle } from "./PathTitle";
import { ShareDialog } from "./share/ShareDialog";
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
  onStartImport: (request: NewImport) => Promise<void>;
  notice: string | null;
  onNotice: (text: string | null) => void;
};

/** One open folder: toolbar, items, menus, dialogs and the image preview. */
export function FolderView({ path, title, nav, refreshKey, compact, leading, onPickFiles, onStartImport, notice, onNotice }: FolderViewProps) {
  const folder = useFolder(path, refreshKey);
  const actions = useFileActions(path, folder.listing.reload, onNotice);
  const tapOpens = useMediaQuery("(pointer: coarse)");
  const [preview, setPreview] = useState<string | null>(null);
  const [sharing, setSharing] = useState<FileEntry | null>(null);
  const [importing, setImporting] = useState(false);
  const images = useMemo(() => folder.entries.filter(isPreviewable), [folder.entries]);

  const handlers: EntryHandlers = {
    onOpen: (entry: FileEntry) => {
      if (entry.kind === "dir") nav.go({ kind: "dir", path: entry.path });
      else if (isPreviewable(entry)) setPreview(entry.path);
      else if (isAudio(entry)) playAudio(entry, folder.entries.filter(isAudio));
      else actions.download([entry]);
    },
    onDownload: actions.download,
    onRename: (entry) => actions.setDialog({ mode: "rename", entry }),
    onTrash: actions.trash,
    onShare: setSharing,
  };
  const background = { onNewFolder: () => actions.setDialog({ mode: "newFolder" }), onUpload: onPickFiles, onRefresh: folder.listing.reload,
    onImport: canImportFrom(path) ? () => setImporting(true) : undefined };
  const { selection, selected, total } = folder;
  const subtitle = selected.length > 0 ? t("files.count.selected", { n: selected.length, total }) : countText(total);
  const createMissing = isFavorite(path) && path ? () => void filesApi.mkdir(path).then(folder.listing.reload, () => onNotice(t("files.error.generic"))) : undefined;
  const previewIndex = images.findIndex((e) => e.path === preview);

  return (
    <>
      <Toolbar
        leading={leading}
        title={<PathTitle path={path} title={title} nav={nav} />}
        subtitle={folder.listing.items ? subtitle : undefined}
        actions={<FolderActions folder={folder} narrow={compact} {...background} />}
        below={compact ? <SearchField value={folder.query} onChange={folder.setQuery} placeholder={t("files.search")} clearLabel={t("files.clearSearch")} /> : undefined}
      />
      <ContextMenuArea items={backgroundItems(background)}>
        {/* The region only catches clicks on empty space and shortcuts bubbling up from its item buttons. */}
        {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/no-noninteractive-tabindex */}
        <section key={path} className={`${styles.content} enter`} tabIndex={0} aria-label={title} onClick={selection.clear} onKeyDown={folderKeyHandler({ path, selected, nav, open: handlers.onOpen, trash: actions.trash })}>
          <FolderBody folder={folder} tapOpens={tapOpens} handlers={handlers} onCreateMissing={createMissing} />
        </section>
      </ContextMenuArea>
      {notice && <Notice text={notice} onDismiss={() => onNotice(null)} />}
      {actions.dialog && <NameDialog state={actions.dialog} onClose={() => actions.setDialog(null)} onSubmit={actions.submitName} />}
      {sharing && <ShareDialog entry={sharing} onClose={() => setSharing(null)} />}
      {importing && <ImportDialog source={path} sourceName={title} onStart={onStartImport} onClose={() => setImporting(false)} />}
      {previewIndex >= 0 && (
        <ImagePreview images={images} index={previewIndex} onIndex={(i) => setPreview(images[i]?.path ?? null)} onClose={() => setPreview(null)} onDownload={(e) => actions.download([e])} />
      )}
    </>
  );
}
