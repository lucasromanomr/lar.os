import { ArrowUpDown, Check, CircleCheck, Columns, Ellipsis, FolderPlus, HardDriveDownload, LayoutGrid, List, Tag, Upload } from "@/design/icons";
import { IconButton, Menu, SearchField } from "@/design";
import { t } from "@/i18n";
import type { Folder } from "../hooks/useFolder";
import { type EntryHandlers, entryItems } from "./entryMenu";
import { backgroundItems, sortItems, viewItems, type BackgroundHandlers } from "./folderMenus";

export type FolderActionsProps = BackgroundHandlers & { folder: Folder; entries: EntryHandlers; narrow: boolean; columnsFit: boolean };

/** Right side of the folder toolbar. Narrow windows fold everything but Upload into "more". */
export function FolderActions({ folder, entries, narrow, columnsFit, ...handlers }: FolderActionsProps) {
  const { selection, selected } = folder;
  if (selection.selecting) {
    const first = selected[0];
    return (
      <>
        {first && (
          <Menu align="end" items={entryItems(first, selected, entries)}
            trigger={<IconButton label={t("files.selection.actions")} variant="ghost"><Ellipsis aria-hidden="true" /></IconButton>} />
        )}
        <IconButton label={t("files.selection.done")} variant="accent" onClick={selection.done}><Check aria-hidden="true" /></IconButton>
      </>
    );
  }
  const upload = handlers.onUpload && (
    <IconButton label={t("files.upload")} variant="accent" onClick={handlers.onUpload}>
      <Upload aria-hidden="true" />
    </IconButton>
  );
  if (narrow) {
    const select = { label: t("files.selection.start"), icon: <CircleCheck aria-hidden="true" />, disabled: !folder.entries.length, onSelect: selection.begin };
    const more = [select, ...backgroundItems(handlers), { kind: "separator" as const }, ...viewItems(folder, columnsFit), { kind: "separator" as const }, ...sortItems(folder)];
    return (
      <>
        <Menu align="end" items={more} trigger={<IconButton label={t("files.more")} variant="ghost"><Ellipsis aria-hidden="true" /></IconButton>} />
        {upload}
      </>
    );
  }
  return (
    <>
      <SearchField value={folder.query} onChange={folder.setQuery} placeholder={t("files.search")} clearLabel={t("files.clearSearch")} />
      <div role="group" aria-label={t("files.view.label")}>
        <IconButton label={t("files.view.icons")} variant="ghost" pressed={folder.view === "icons"} onClick={() => folder.setView("icons")}>
          <LayoutGrid aria-hidden="true" />
        </IconButton>
        <IconButton label={t("files.view.list")} variant="ghost" pressed={folder.view === "list"} onClick={() => folder.setView("list")}>
          <List aria-hidden="true" />
        </IconButton>
        {columnsFit && <IconButton label={t("files.view.columns")} variant="ghost" pressed={folder.view === "columns"} onClick={() => folder.setView("columns")}>
          <Columns aria-hidden="true" />
        </IconButton>}
      </div>
      <Menu align="end" items={sortItems(folder)} trigger={<IconButton label={t("files.sort.label")} variant="ghost"><ArrowUpDown aria-hidden="true" /></IconButton>} />
      {handlers.onImport && (
        <IconButton label={t("files.import.menu")} variant="ghost" onClick={handlers.onImport}>
          <HardDriveDownload aria-hidden="true" />
        </IconButton>
      )}
      {handlers.onUploadTags && (
        <IconButton label={t("files.autoTags.menu")} variant="ghost" onClick={handlers.onUploadTags}>
          <Tag aria-hidden="true" />
        </IconButton>
      )}
      {handlers.onNewFolder && (
        <IconButton label={t("files.newFolder")} variant="ghost" onClick={handlers.onNewFolder}>
          <FolderPlus aria-hidden="true" />
        </IconButton>
      )}
      {upload}
    </>
  );
}
