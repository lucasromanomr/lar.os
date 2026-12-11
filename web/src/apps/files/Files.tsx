import { useCallback, useEffect, useRef, useState } from "react";
import { SplitView, useElementWidth, useMediaQuery, useSidebarOpen, useTitleSlot } from "@/design";
import { t } from "@/i18n";
import { isReadOnlyPath } from "@/api/spaces";
import { FilesSidebar } from "./components/FilesSidebar";
import { useDropInto } from "./hooks/useDropInto";
import { FolderView } from "./components/FolderView";
import { NavButtons } from "./components/NavButtons";
import { CloudView } from "./components/cloud/CloudView";
import { LinksView } from "./components/share/LinksView";
import { TrashView } from "./components/TrashView";
import { ImportPanel } from "./components/imports/ImportPanel";
import { UploadPanel } from "./components/UploadPanel";
import { DropZone } from "./components/DropZone";

import { useHistoryNav } from "./hooks/useHistoryNav";
import { useFilesRequests } from "./hooks/useReveal";
import { useNotice } from "./hooks/useNotice";
import { useImports } from "./hooks/useImports";
import { useUploads } from "./hooks/useUploads";
import type { Location } from "./lib/history";
import { readFolder, pickedFolder, type FolderContents, type FsEntry } from "./lib/dropped";
import { locationTitle } from "./lib/places";
import styles from "./Files.module.css";

/** Below this width of the app itself the sidebar floats over the content (as in SplitView). */
const NARROW_PX = 640;
/** Below this width of the content panel the toolbar folds its controls into a menu. */
const COMPACT_PX = 720;
/** Sidebar column plus the gaps around the panel. */
const SIDEBAR_PX = 220;

/** Makes a file input pick a whole folder; React has no typed prop for it. */
const FOLDER_PICKER = { webkitdirectory: "" } as Record<string, string>;

/** The Files app: a Finder-style browser for the server's files root. */
export function Files() {
  const nav = useHistoryNav();
  const frame = useRef<HTMLDivElement>(null);
  const width = useElementWidth(frame);
  const narrow = width > 0 && width < NARROW_PX;
  const touch = useMediaQuery("(pointer: coarse)");
  const [wideOpen, , toggleWide] = useSidebarOpen("files"); // per device; narrow windows' floating sidebar starts closed
  const titleSlot = useTitleSlot(); // in a window the wide toggle lives in the title bar
  const [narrowOpen, setNarrowOpen] = useState(false);
  const sidebarVisible = narrow ? narrowOpen : wideOpen;
  const panelWidth = width - (sidebarVisible && !narrow ? SIDEBAR_PX : 0);
  const compact = width > 0 && panelWidth < COMPACT_PX;
  const [notice, setNotice] = useNotice();
  const [refreshKey, setRefreshKey] = useState(0);
  const picker = useRef<HTMLInputElement>(null);
  const folderPicker = useRef<HTMLInputElement>(null);

  const { location } = nav;
  const dir = location.kind === "dir" ? location.path : null;
  const dirRef = useRef(dir);
  useEffect(() => void (dirRef.current = dir), [dir]);
  const refreshIfShown = (changed: string) => changed === dirRef.current && setRefreshKey((n) => n + 1);
  const uploads = useUploads(refreshIfShown);
  const imports = useImports(refreshIfShown);
  const drop = useDropInto(setNotice, useCallback(() => setRefreshKey((n) => n + 1), []));

  const toggleSidebar = narrow ? () => setNarrowOpen((open) => !open) : toggleWide;
  const select = useCallback((to: Location) => {
    nav.go(to);
    setNarrowOpen(false);
  }, [nav]);
  const addFolder = (contents: FolderContents, to: string) =>
    uploads.addFolder(contents, to).catch(() => setNotice(t("files.upload.folderFailed")));
  const addFiles = (files: File[], folders: FsEntry[] = []) => {
    if (dir === null) return;
    uploads.add(files, dir);
    // The drop target is remembered: reading a big folder may outlast a change of folder.
    for (const folder of folders) {
      readFolder(folder).then(
        (contents) => addFolder(contents, dir),
        (error: unknown) => setNotice(t(error instanceof Error && error.message === "too_many" ? "files.upload.tooMany" : "files.upload.folderFailed")),
      );
    }
  };

  const reveal = useFilesRequests((path) => select({ kind: "dir", path }));
  const title = locationTitle(location);
  const leading = <NavButtons nav={nav} compact={compact} sidebarVisible={sidebarVisible} sidebarButton={narrow || (!wideOpen && !titleSlot)} onToggleSidebar={toggleSidebar} />;
  return (
    <div ref={frame} className={styles.app}>
      <SplitView sidebarVisible={sidebarVisible} sidebarWidth={SIDEBAR_PX} sidebarToggle={narrow ? undefined : { label: t("common.hideSidebar"), showLabel: t("common.showSidebar"), onToggle: toggleWide }} sidebar={<FilesSidebar location={location} onSelect={select} iconSize={touch ? 30 : 24} onError={setNotice} drop={drop} />}>
        <DropZone target={dir === null || isReadOnlyPath(dir) ? null : title || t("files.home")} onFiles={addFiles}>
          {location.kind === "trash" && <TrashView leading={leading} notice={notice} onNotice={setNotice} />}
          {location.kind === "links" && <LinksView leading={leading} notice={notice} onNotice={setNotice} />}
          {location.kind === "cloud" && <CloudView leading={leading} notice={notice} onNotice={setNotice} onOpen={(path) => select({ kind: "dir", path })} />}
          {(location.kind === "recents" || location.kind === "tag") && (
            <FolderView key={title} collection={location.kind === "tag" ? { kind: "tag", color: location.color } : { kind: "recents" }} path="" title={title} nav={nav} refreshKey={refreshKey} compact={compact} leading={leading} onPickFiles={() => undefined} onStartImport={imports.start} notice={notice} onNotice={setNotice} drop={drop} />
          )}
          {dir !== null && (
            <FolderView path={dir} reveal={reveal?.dir === dir ? reveal : undefined} roomForColumns={!narrow} title={title} nav={nav} refreshKey={refreshKey} compact={compact} leading={leading} onPickFiles={() => picker.current?.click()} onPickFolder={() => folderPicker.current?.click()} onStartImport={imports.start} notice={notice} onNotice={setNotice} drop={drop} />
          )}
        </DropZone>
      </SplitView>
      {narrow && sidebarVisible && (
        <button type="button" className={styles.scrim} aria-label={t("files.toggleSidebar")} onClick={toggleSidebar} />
      )}
      <div className={styles.corner}>
        <ImportPanel imports={imports} />
        <UploadPanel uploads={uploads} />
      </div>
      <input
        ref={picker}
        type="file"
        multiple
        hidden
        onChange={(event) => {
          addFiles(Array.from(event.currentTarget.files ?? []));
          event.currentTarget.value = "";
        }}
      />
      <input
        ref={folderPicker}
        type="file"
        hidden
        {...FOLDER_PICKER}
        onChange={(event) => {
          const files = Array.from(event.currentTarget.files ?? []);
          if (dir !== null && files.length > 0) void addFolder(pickedFolder(files), dir);
          event.currentTarget.value = "";
        }}
      />
    </div>
  );
}
