import { ArrowUpDown, Columns, Ellipsis, FolderPlus, HardDriveDownload, LayoutGrid, List, Tag, Upload } from "@/design/icons";
import { IconButton, Menu, SearchField } from "@/design";
import { t } from "@/i18n";
import type { Folder } from "../hooks/useFolder";
import { backgroundItems, sortItems, viewItems, type BackgroundHandlers } from "./folderMenus";

export type FolderActionsProps = BackgroundHandlers & { folder: Folder; narrow: boolean; columnsFit: boolean };

/** Right side of the folder toolbar. Narrow windows fold everything but Upload into "more". */
export function FolderActions({ folder, narrow, columnsFit, ...handlers }: FolderActionsProps) {
  const upload = handlers.onUpload && (
    <IconButton label={t("files.upload")} variant="accent" onClick={handlers.onUpload}>
      <Upload aria-hidden="true" />
    </IconButton>
  );
  if (narrow) {
    const more = [...backgroundItems(handlers), { kind: "separator" as const }, ...viewItems(folder, columnsFit), { kind: "separator" as const }, ...sortItems(folder)];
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
