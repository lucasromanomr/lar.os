import * as Ctx from "@radix-ui/react-context-menu";
import {
  ChevronLeft,
  ChevronRight,
  Download,
  FileText,
  FolderPlus,
  HardDrive,
  House,
  LayoutGrid,
  List,
  type LucideIcon,
  Search,
  Trash2,
  Upload,
  Clapperboard,
  ArrowDownCircle,
} from "lucide-react";
import { type DragEvent, type KeyboardEvent, type MouseEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ApiError, api } from "../../api/client";
import { type MessageKey, t } from "../../i18n";
import { useCommands, useWindow } from "../../shell/context";
import { Toolbar, ToolbarSpacer } from "../../shell/Toolbar";
import { CompactList, IconGrid, ListTable } from "./FilesViews";
import { FileIcon } from "./FileIcon";
import {
  type History,
  type Location,
  PLACES,
  type Sort,
  type SortKey,
  type ViewMode,
  baseName,
  canGoBack,
  canGoForward,
  crumbs,
  current,
  goBack,
  goForward,
  historyStart,
  joinPath,
  matches,
  navigate,
  parentPath,
  previewable,
  rangeOf,
  sortEntries,
  uniqueName,
} from "./model";
import { type Row, asEntry, rowFromEntry, rowFromTrash } from "./rows";

const DRAG_MIME = "application/x-lar-paths";
const VIEW_KEY = "lar.files.view";

const PLACE_ICONS: Record<(typeof PLACES)[number]["id"], LucideIcon> = {
  home: House,
  documents: FileText,
  downloads: ArrowDownCircle,
  media: Clapperboard,
};

type Upload = { id: number; name: string; progress: number; failed: boolean };

function errorText(error: unknown, name?: string): string {
  const code = error instanceof ApiError ? error.code : "";
  const key: Record<string, MessageKey> = {
    conflict: "files.error.conflict",
    not_found: "files.error.notFound",
    forbidden: "files.error.forbidden",
    invalid: "files.error.invalid",
    network: "auth.error.network",
  };
  return t(key[code] ?? "files.error.generic", { name: name ?? "" });
}

function readView(): ViewMode {
  return globalThis.localStorage?.getItem(VIEW_KEY) === "list" ? "list" : "icons";
}

export function Files() {
  const win = useWindow();
  const compact = win.mode === "handheld";
  const [history, setHistory] = useState<History>(() => historyStart({ kind: "dir", path: "" }));
  const loc = current(history);
  const [rows, setRows] = useState<Row[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [view, setViewState] = useState<ViewMode>(readView);
  const [sort, setSort] = useState<Sort>({ key: "name", descending: false });
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [anchor, setAnchor] = useState<number | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [uploads, setUploads] = useState<Upload[]>([]);
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const [reload, setReload] = useState(0);
  const fileInput = useRef<HTMLInputElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const uploadId = useRef(0);

  const go = useCallback((location: Location) => {
    setHistory((h) => navigate(h, location));
    setQuery("");
  }, []);
  const refresh = () => setReload((n) => n + 1);

  const setView = (mode: ViewMode) => {
    setViewState(mode);
    globalThis.localStorage?.setItem(VIEW_KEY, mode);
  };

  // Opened with an argument: a folder path, or "@trash".
  useEffect(() => {
    if (!win.arg) return;
    go(win.arg.value === "@trash" ? { kind: "trash" } : { kind: "dir", path: win.arg.value });
  }, [win.arg, go]);

  // A new place starts with nothing selected; a reload of the same place keeps the selection.
  useEffect(() => {
    setRows(null);
    setSelected(new Set());
    setAnchor(null);
    setRenaming(null);
  }, [loc]);

  useEffect(() => {
    let live = true;
    setLoadError(null);
    const load =
      loc.kind === "trash"
        ? api.files.listTrash().then((items) => items.map(rowFromTrash))
        : api.files.list(loc.path).then((listing) => listing.entries.map(rowFromEntry));
    load.then(
      (next) => live && setRows(next),
      (e: unknown) => live && setLoadError(errorText(e)),
    );
    return () => {
      live = false;
    };
    // `loc` is derived from history; its identity changes only with navigation.
  }, [loc, reload]);

  // Gentle auto-dismiss for action errors.
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(null), 5000);
    return () => clearTimeout(timer);
  }, [notice]);

  const visible = useMemo(() => {
    if (!rows) return [];
    const filtered = rows.filter((r) => matches(r.name, query));
    const sorted = sortEntries(filtered.map(asEntry), sort);
    const byKey = new Map(filtered.map((r) => [r.key, r]));
    return sorted.map((e) => byKey.get(e.path)!).filter(Boolean);
  }, [rows, query, sort]);

  const selectedRows = visible.filter((r) => selected.has(r.key));
  const single = selectedRows.length === 1 ? selectedRows[0] : undefined;
  const inTrash = loc.kind === "trash";
  const dirPath = loc.kind === "dir" ? loc.path : "";
  /** Favourite folders show their translated name; any other folder its own. */
  const folderLabel = (path: string) => {
    const place = PLACES.find((p) => p.path === path);
    return place ? t(`files.place.${place.id}` as MessageKey) : baseName(path);
  };
  const title = inTrash ? t("files.place.trash") : folderLabel(loc.path);

  // Handheld nav bar: folder name as title, back goes to the parent folder.
  const { setTitle, setBack } = win;
  useEffect(() => {
    setTitle(title === t("files.place.home") ? null : title);
    const parent = loc.kind === "dir" ? parentPath(loc.path) : "";
    if (parent === null) setBack(null);
    else
      setBack({
        label: folderLabel(parent),
        run: () => go({ kind: "dir", path: parent }),
      });
  }, [title, loc, setTitle, setBack, go]);

  // ---------- actions ----------
  const act = async (work: () => Promise<unknown>, name?: string) => {
    try {
      await work();
    } catch (e) {
      setNotice(errorText(e, name));
    } finally {
      refresh();
    }
  };

  const openRow = (row: Row) => {
    if (row.trashId !== undefined || !row.path) return;
    if (row.isDir) go({ kind: "dir", path: row.path });
    else if (previewable(row.kind)) window.open(api.files.downloadUrl(row.path, true), "_blank", "noopener");
    else download([row]);
  };

  const download = (list: Row[]) => {
    for (const row of list) {
      if (!row.path || row.isDir) continue;
      const a = document.createElement("a");
      a.href = api.files.downloadUrl(row.path);
      a.download = row.name;
      document.body.append(a);
      a.click();
      a.remove();
    }
  };

  const rename = (row: Row, name: string) => {
    setRenaming(null);
    const next = name.trim();
    if (!row.path || !next || next === row.name) return;
    void act(() => api.files.rename(row.path!, next), next).then(() => setSelected(new Set([joinPath(dirPath, next)])));
  };

  const newFolder = () => {
    if (inTrash) return;
    const name = uniqueName(t("files.untitledFolder"), new Set(rows?.map((r) => r.name)));
    const path = joinPath(dirPath, name);
    void act(() => api.files.mkdir(path), name).then(() => {
      setSelected(new Set([path]));
      setRenaming(path);
    });
  };

  const trash = (list: Row[]) => {
    const paths = list.flatMap((r) => (r.path ? [r.path] : []));
    if (paths.length) void act(async () => {
      for (const p of paths) await api.files.trash(p);
    });
  };

  const restore = (list: Row[]) =>
    void act(async () => {
      for (const r of list) if (r.trashId !== undefined) await api.files.restore(r.trashId);
    }, list[0]?.name);

  const deleteForever = (list: Row[]) => {
    if (!list.length || !window.confirm(t("files.confirmDelete", { n: list.length }))) return;
    void act(async () => {
      for (const r of list) if (r.trashId !== undefined) await api.files.deleteForever(r.trashId);
    });
  };

  const move = (paths: string[], toDir: string) => {
    const valid = paths.filter((p) => p !== toDir && parentPath(p) !== toDir && !toDir.startsWith(`${p}/`));
    if (valid.length) void act(async () => {
      for (const p of valid) await api.files.move(p, toDir);
    }, baseName(valid[0]!));
  };

  const upload = (files: FileList | File[], dir: string) => {
    const list = Array.from(files);
    if (!list.length) return;
    const jobs = list.map((file) => ({ id: ++uploadId.current, name: file.name, progress: 0, failed: false, file }));
    setUploads((u) => [...u, ...jobs.map(({ file: _file, ...job }) => job)]);
    void (async () => {
      for (const job of jobs) {
        try {
          await api.files.upload(dir, job.file, (progress) =>
            setUploads((u) => u.map((x) => (x.id === job.id ? { ...x, progress } : x))),
          );
          setUploads((u) => u.filter((x) => x.id !== job.id));
        } catch (e) {
          setUploads((u) => u.filter((x) => x.id !== job.id));
          setNotice(errorText(e, job.name));
        }
        refresh();
      }
    })();
  };

  const parent = loc.kind === "dir" ? parentPath(loc.path) : null;

  // ---------- menu bar commands ----------
  useCommands("files", {
    run(command) {
      const placeCommand = /^go\.(\w+)$/.exec(command)?.[1];
      if (placeCommand === "trash") return go({ kind: "trash" });
      const place = PLACES.find((p) => p.id === placeCommand);
      if (place) return go({ kind: "dir", path: place.path });
      const sortKey = /^sort\.(\w+)$/.exec(command)?.[1] as SortKey | undefined;
      if (sortKey) return setSort((s) => ({ key: sortKey, descending: s.key === sortKey ? !s.descending : false }));
      switch (command) {
        case "newFolder":
          return newFolder();
        case "upload":
          return fileInput.current?.click();
        case "open":
          return single && openRow(single);
        case "download":
          return download(selectedRows);
        case "rename":
          return single?.path && setRenaming(single.path);
        case "trash":
          return inTrash ? deleteForever(selectedRows) : trash(selectedRows);
        case "selectAll":
          return setSelected(new Set(visible.map((r) => r.key)));
        case "view.icons":
          return setView("icons");
        case "view.list":
          return setView("list");
        case "back":
          return setHistory(goBack);
        case "forward":
          return setHistory(goForward);
        case "up":
          return parent !== null && go({ kind: "dir", path: parent });
      }
    },
    state(command) {
      if (command === "view.icons") return { checked: view === "icons" };
      if (command === "view.list") return { checked: view === "list" };
      if (command.startsWith("sort.")) return { checked: command === `sort.${sort.key}` };
      if (command === "back") return { disabled: !canGoBack(history) };
      if (command === "forward") return { disabled: !canGoForward(history) };
      if (command === "up") return { disabled: parent === null };
      if (command === "newFolder" || command === "upload") return { disabled: inTrash };
      if (command === "open" || command === "rename") return { disabled: !single || inTrash };
      if (command === "download") return { disabled: inTrash || !selectedRows.some((r) => !r.isDir) };
      if (command === "trash") return { disabled: selectedRows.length === 0 };
      return {};
    },
  });

  // ---------- selection & keyboard ----------
  const select = (row: Row, index: number, event: MouseEvent | KeyboardEvent) => {
    if (event.shiftKey && anchor !== null) {
      setSelected(new Set(rangeOf(visible, anchor, index).map((r) => r.key)));
      return;
    }
    if (event.metaKey || event.ctrlKey) {
      setSelected((s) => {
        const next = new Set(s);
        if (next.has(row.key)) next.delete(row.key);
        else next.add(row.key);
        return next;
      });
    } else if (!selected.has(row.key) || event.type !== "contextmenu") {
      setSelected(new Set([row.key]));
    }
    setAnchor(index);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (renaming || (e.target as HTMLElement).tagName === "INPUT") return;
    const index = single ? visible.indexOf(single) : -1;
    const step = (delta: number) => {
      const next = visible[Math.min(visible.length - 1, Math.max(0, index + delta))];
      if (next) {
        setSelected(new Set([next.key]));
        setAnchor(visible.indexOf(next));
      }
      e.preventDefault();
    };
    if ((e.metaKey || e.altKey) && e.key === "ArrowUp") {
      e.preventDefault();
      if (parent !== null) go({ kind: "dir", path: parent });
    } else if (e.key === "ArrowDown" || e.key === "ArrowRight") step(1);
    else if (e.key === "ArrowUp" || e.key === "ArrowLeft") step(-1);
    else if (e.key === "Enter" && single) openRow(single);
    else if (e.key === "F2" && single?.path) setRenaming(single.path);
    else if ((e.key === "Delete" || (e.key === "Backspace" && (e.metaKey || e.ctrlKey))) && selectedRows.length) {
      e.preventDefault();
      if (inTrash) deleteForever(selectedRows);
      else trash(selectedRows);
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "a") {
      e.preventDefault();
      setSelected(new Set(visible.map((r) => r.key)));
    }
  };

  // ---------- drag & drop ----------
  const dragPayload = (e: DragEvent): string[] | null => {
    const raw = e.dataTransfer.getData(DRAG_MIME);
    if (!raw) return null;
    try {
      const value = JSON.parse(raw) as unknown;
      return Array.isArray(value) ? value.filter((p): p is string => typeof p === "string") : null;
    } catch {
      return null;
    }
  };
  const carries = (e: DragEvent) => e.dataTransfer.types.includes(DRAG_MIME) || e.dataTransfer.types.includes("Files");

  const dropProps = (target: string, onDrop: (e: DragEvent) => void) => ({
    onDragOver: (e: DragEvent) => {
      if (!carries(e)) return;
      e.preventDefault();
      e.stopPropagation();
      e.dataTransfer.dropEffect = e.dataTransfer.types.includes("Files") ? "copy" : "move";
      setDropTarget(target);
    },
    onDragLeave: (e: DragEvent) => {
      if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropTarget((d) => (d === target ? null : d));
    },
    onDrop: (e: DragEvent) => {
      e.preventDefault();
      e.stopPropagation();
      setDropTarget(null);
      onDrop(e);
    },
  });

  /** Drop on a folder (or a sidebar place): move our items there, or upload files from the computer. */
  const dropInto = (dir: string) => (e: DragEvent) => {
    const paths = dragPayload(e);
    if (paths) move(paths, dir);
    else if (e.dataTransfer.files.length) upload(e.dataTransfer.files, dir);
  };
  const dropToTrash = (e: DragEvent) => {
    const paths = dragPayload(e);
    if (paths) void act(async () => {
      for (const p of paths) await api.files.trash(p);
    });
  };

  const itemProps = (row: Row, index: number) => ({
    selected: selected.has(row.key),
    renaming: renaming !== null && renaming === row.path,
    dropping: dropTarget === row.key,
    onPointerDown: (e: MouseEvent) => {
      if (e.button === 0) select(row, index, e);
    },
    onContextMenu: (e: MouseEvent) => select(row, index, e),
    onDoubleClick: () => openRow(row),
    onRename: (name: string | null) => (name === null ? setRenaming(null) : rename(row, name)),
    draggable: !inTrash && !compact && renaming !== row.path,
    onDragStart: (e: DragEvent) => {
      const paths = selected.has(row.key) ? selectedRows.flatMap((r) => (r.path ? [r.path] : [])) : [row.path!];
      e.dataTransfer.setData(DRAG_MIME, JSON.stringify(paths));
      e.dataTransfer.effectAllowed = "move";
    },
    drop: row.isDir && row.path && !inTrash ? dropProps(row.key, dropInto(row.path)) : undefined,
  });

  // ---------- context menu ----------
  const menuItem = (label: MessageKey, onSelect: () => void, opts: { disabled?: boolean; danger?: boolean } = {}) => (
    <Ctx.Item className={`menu-item${opts.danger ? " is-danger" : ""}`} disabled={opts.disabled} onSelect={onSelect}>
      <span className="menu-check" />
      <span className="menu-label">{t(label)}</span>
    </Ctx.Item>
  );
  const sepItem = <Ctx.Separator className="menu-sep" />;

  const contextItems =
    selectedRows.length === 0 ? (
      inTrash ? (
        menuItem("files.emptyTrash", () => deleteForever(visible), { disabled: visible.length === 0 })
      ) : (
        <>
          {menuItem("files.newFolder", newFolder)}
          {menuItem("files.upload", () => fileInput.current?.click())}
          {sepItem}
          {menuItem("files.view.icons", () => setView("icons"))}
          {menuItem("files.view.list", () => setView("list"))}
        </>
      )
    ) : inTrash ? (
      <>
        {menuItem("files.putBack", () => restore(selectedRows))}
        {sepItem}
        {menuItem("files.deleteForever", () => deleteForever(selectedRows), { danger: true })}
      </>
    ) : (
      <>
        {menuItem("files.open", () => single && openRow(single), { disabled: !single })}
        {menuItem("files.download", () => download(selectedRows), { disabled: !selectedRows.some((r) => !r.isDir) })}
        {sepItem}
        {menuItem("files.rename", () => single?.path && setRenaming(single.path), { disabled: !single })}
        {menuItem("files.newFolder", newFolder)}
        {sepItem}
        {menuItem("files.moveToTrash", () => trash(selectedRows), { danger: true })}
      </>
    );

  // ---------- render ----------
  const viewProps = { rows: visible, itemProps, focused: win.focused, sort, onSort: setSort };

  const body = loadError ? (
    <div className="empty" role="alert">
      <strong>{loadError}</strong>
      <button type="button" className="btn sq" onClick={refresh}>
        {t("common.retry")}
      </button>
    </div>
  ) : !rows ? (
    <div className="empty">
      <span className="spinner" aria-label={t("common.loading")} />
    </div>
  ) : visible.length === 0 ? (
    <div className="empty">
      <FileIcon kind={inTrash ? "file" : "folder"} name="" size={56} />
      <strong>{query ? t("files.noMatches") : t(inTrash ? "files.trashEmpty" : "files.folderEmpty")}</strong>
      {!query && !inTrash && <p>{t("files.dropHint")}</p>}
    </div>
  ) : compact ? (
    <CompactList {...viewProps} />
  ) : view === "icons" ? (
    <IconGrid {...viewProps} />
  ) : (
    <ListTable {...viewProps} />
  );

  const status = rows
    ? selectedRows.length > 0
      ? t("files.status.selected", { n: selectedRows.length, total: visible.length })
      : t("files.status.items", { n: visible.length })
    : "";

  const hiddenInput = (
    <input
      ref={fileInput}
      type="file"
      multiple
      hidden
      onChange={(e) => {
        if (e.target.files) upload(e.target.files, dirPath);
        e.target.value = "";
      }}
    />
  );

  const uploadsBar = uploads.length > 0 && (
    <div className="files-uploads" role="status">
      <Upload aria-hidden="true" />
      <span>{t("files.uploading", { n: uploads.length, name: uploads[0]!.name })}</span>
      <span className="meter">
        <span className="meter-fill" style={{ width: `${Math.round((uploads[0]!.progress ?? 0) * 100)}%` }} />
      </span>
    </div>
  );

  const noticeBar = notice && (
    <div className="files-notice sq" role="alert" onClick={() => setNotice(null)}>
      {notice}
    </div>
  );

  const contentArea = (
    <Ctx.Root>
      <Ctx.Trigger asChild>
        <div
          ref={content}
          className={`files-content${dropTarget === "@here" ? " is-drop" : ""}`}
          tabIndex={0}
          role="region"
          aria-label={title}
          onKeyDown={onKeyDown}
          onPointerDown={(e) => {
            if (e.target === e.currentTarget || (e.target as HTMLElement).classList.contains("files-grid")) {
              setSelected(new Set());
              setRenaming(null);
            }
          }}
          onContextMenu={(e) => {
            if (!(e.target as HTMLElement).closest("[data-row]")) setSelected(new Set());
          }}
          {...(inTrash ? {} : dropProps("@here", dropInto(dirPath)))}
        >
          {body}
        </div>
      </Ctx.Trigger>
      <Ctx.Portal>
        <Ctx.Content className="menu sq-shadow" collisionPadding={8}>
          <div className="menu-panel sq sq-masked-shadow">{contextItems}</div>
        </Ctx.Content>
      </Ctx.Portal>
    </Ctx.Root>
  );

  if (compact) {
    return (
      <div className="files is-compact">
        {hiddenInput}
        <div className="files-compact-bar">
          <label className="search sq">
            <Search aria-hidden="true" />
            <input type="search" placeholder={t("files.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
          </label>
          {!inTrash && (
            <>
              <button type="button" className="icon-btn sq" aria-label={t("files.newFolder")} onClick={newFolder}>
                <FolderPlus aria-hidden="true" />
              </button>
              <button type="button" className="icon-btn sq" aria-label={t("files.upload")} onClick={() => fileInput.current?.click()}>
                <Upload aria-hidden="true" />
              </button>
            </>
          )}
          {inTrash && visible.length > 0 && (
            <button type="button" className="btn sq" onClick={() => deleteForever(visible)}>
              {t("files.emptyTrash")}
            </button>
          )}
        </div>
        {uploadsBar}
        {noticeBar}
        {contentArea}
        {loc.kind === "dir" && loc.path === "" && (
          <ul className="compact-places sq">
            <li>
              <button type="button" onClick={() => go({ kind: "trash" })}>
                <Trash2 aria-hidden="true" />
                <span>{t("files.place.trash")}</span>
                <ChevronRight aria-hidden="true" className="chevron" />
              </button>
            </li>
          </ul>
        )}
      </div>
    );
  }

  const placeButton = (key: string, label: string, Icon: LucideIcon, active: boolean, onClick: () => void, drop?: object) => (
    <li key={key}>
      <button
        type="button"
        className={`sidebar-item sq${active ? " is-active" : ""}${dropTarget === key ? " is-drop" : ""}`}
        aria-current={active ? "page" : undefined}
        onClick={onClick}
        {...drop}
      >
        <Icon aria-hidden="true" />
        <span>{label}</span>
      </button>
    </li>
  );

  return (
    <div className="files">
      {hiddenInput}
      <aside className="sidebar" onPointerDown={(e) => !(e.target as HTMLElement).closest("button") && win.beginDrag(e)}>
        <div className="sidebar-top" onDoubleClick={win.toggleZoom} />
        <nav aria-label={t("files.favourites")}>
          <h3 className="sidebar-heading">{t("files.favourites")}</h3>
          <ul>
            {PLACES.map((p) =>
              placeButton(
                `@place-${p.id}`,
                t(`files.place.${p.id}` as MessageKey),
                PLACE_ICONS[p.id],
                loc.kind === "dir" && loc.path === p.path,
                () => go({ kind: "dir", path: p.path }),
                dropProps(`@place-${p.id}`, dropInto(p.path)),
              ),
            )}
          </ul>
          <h3 className="sidebar-heading">{t("files.locations")}</h3>
          <ul>
            {placeButton("@server", t("files.server"), HardDrive, false, () => go({ kind: "dir", path: "" }))}
            {placeButton("@trash", t("files.place.trash"), Trash2, inTrash, () => go({ kind: "trash" }), dropProps("@trash", dropToTrash))}
          </ul>
        </nav>
      </aside>

      <div className="files-main">
        <Toolbar inset={false} className="files-toolbar">
          <div className="nav-buttons">
            <button type="button" className="icon-btn sq" aria-label={t("files.back")} disabled={!canGoBack(history)} onClick={() => setHistory(goBack)}>
              <ChevronLeft aria-hidden="true" />
            </button>
            <button
              type="button"
              className="icon-btn sq"
              aria-label={t("files.forward")}
              disabled={!canGoForward(history)}
              onClick={() => setHistory(goForward)}
            >
              <ChevronRight aria-hidden="true" />
            </button>
          </div>
          <h2 className="files-title">{title}</h2>
          <ToolbarSpacer />
          <div className="segmented sq" role="group" aria-label={t("files.viewAs")}>
            <button type="button" className="sq" aria-pressed={view === "icons"} aria-label={t("files.view.icons")} onClick={() => setView("icons")}>
              <LayoutGrid aria-hidden="true" />
            </button>
            <button type="button" className="sq" aria-pressed={view === "list"} aria-label={t("files.view.list")} onClick={() => setView("list")}>
              <List aria-hidden="true" />
            </button>
          </div>
          {inTrash ? (
            <button type="button" className="btn sq" disabled={!visible.length} onClick={() => deleteForever(visible)}>
              {t("files.emptyTrash")}
            </button>
          ) : (
            <>
              <button type="button" className="icon-btn sq" aria-label={t("files.newFolder")} title={t("files.newFolder")} onClick={newFolder}>
                <FolderPlus aria-hidden="true" />
              </button>
              <button
                type="button"
                className="icon-btn sq"
                aria-label={t("files.upload")}
                title={t("files.upload")}
                onClick={() => fileInput.current?.click()}
              >
                <Upload aria-hidden="true" />
              </button>
              <button
                type="button"
                className="icon-btn sq"
                aria-label={t("files.download")}
                title={t("files.download")}
                disabled={!selectedRows.some((r) => !r.isDir)}
                onClick={() => download(selectedRows)}
              >
                <Download aria-hidden="true" />
              </button>
            </>
          )}
          <label className="search sq files-search">
            <Search aria-hidden="true" />
            <input type="search" placeholder={t("files.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
          </label>
        </Toolbar>

        {noticeBar}
        {contentArea}

        <footer className="files-footer">
          {uploadsBar || (
            <>
              <ol className="pathbar" aria-label={t("files.path")}>
                {inTrash ? (
                  <li>
                    <Trash2 aria-hidden="true" />
                    {t("files.place.trash")}
                  </li>
                ) : (
                  crumbs(loc.path).map((p, i, all) => (
                    <li key={p}>
                      <button type="button" onClick={() => go({ kind: "dir", path: p })} {...dropProps(`@crumb-${p}`, dropInto(p))}>
                        {i === 0 ? <HardDrive aria-hidden="true" /> : <FileIcon kind="folder" name="" size={14} />}
                        {i === 0 ? t("files.server") : folderLabel(p)}
                      </button>
                      {i < all.length - 1 && <ChevronRight aria-hidden="true" className="pathbar-sep" />}
                    </li>
                  ))
                )}
              </ol>
              <span className="files-status">{status}</span>
            </>
          )}
        </footer>
      </div>
    </div>
  );
}
