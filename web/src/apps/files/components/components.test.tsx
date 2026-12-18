import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { FileEntry } from "@/api/files";
import type { Folder } from "../hooks/useFolder";
import type { Selection } from "../hooks/useSelection";
import type { MenuItem } from "@/design";
import { setCurrentUser } from "@/auth/currentUser";
import { entryItems, type EntryHandlers } from "./entryMenu";
import { FileList } from "./FileList";
import { FolderBody } from "./FolderBody";
import { UploadRow } from "./UploadRow";

const entry = (name: string, kind: FileEntry["kind"] = "file"): FileEntry => ({ name, path: `Docs/${name}`, kind, sizeBytes: 2048, modified: "2026-12-10T12:00:00Z" });
const handlers: EntryHandlers = {
  onOpen: vi.fn(), onDownload: vi.fn(), onRename: vi.fn(), onTrash: vi.fn(), onShare: vi.fn(), onInfo: vi.fn(), onVersions: vi.fn(), onOpenWith: vi.fn(), onTags: vi.fn(), onDuplicate: vi.fn(),
  onCompress: vi.fn(), onExtract: vi.fn(), onCopy: vi.fn(), onCopyPaths: vi.fn(), onCut: vi.fn(), onShareNetwork: vi.fn(),
  onAddToSidebar: vi.fn(), isPinned: (path) => path === "Docs/Pinned",
  stopNetworkFor: (path) => (path === "Docs/Shared" ? vi.fn() : undefined),
};
const selection: Selection = { selecting: false, begin: vi.fn(), done: vi.fn(), paths: new Set(), click: vi.fn(), ensure: vi.fn(), clear: vi.fn() };
const labels = (items: MenuItem[]) => items.map((i) => (i.kind === "separator" ? "—" : i.label));

describe("entry menu", () => {
  it("offers single-item actions for one item", () => {
    const edit = ["Duplicate", "—", "Copy", "Copy Path", "Cut"];
    expect(labels(entryItems(entry("a.txt"), [], handlers))).toEqual([
      "Open", "Open With…", "Download", "Get Info", "Previous Versions…", "Rename…", "—", edit[0], "Compress “a.txt”", ...edit.slice(1), "—", "Share Link…", "—", "Tags…", "—", "Move to Trash",
    ]);
    expect(labels(entryItems(entry("Photos", "dir"), [], { ...handlers, onPasteInto: vi.fn() }))).toEqual([
      "Open", "Get Info", "Rename…", "—", edit[0], "Compress “Photos”", ...edit.slice(1), "Paste into Folder", "—", "Share Link…", "Share on Network…", "Add to Sidebar", "—", "Tags…", "—", "Move to Trash",
    ]);
    expect(labels(entryItems({ ...entry("a.txt"), path: "::1/a.txt" }, [], handlers))).not.toContain("Previous Versions…");
    expect(labels(entryItems(entry("shortcut", "symlink"), [], handlers))).not.toContain("Previous Versions…");
    expect(labels(entryItems(entry("Pinned", "dir"), [], handlers))).not.toContain("Add to Sidebar");
    expect(labels(entryItems(entry("Shared", "dir"), [], handlers))).toContain("Stop Sharing on Network");
    expect(labels(entryItems(entry("Photos", "dir"), [], handlers))).not.toContain("Stop Sharing on Network");
  });

  it("leaves sharing to administrators", () => {
    setCurrentUser({ username: "ana", role: "member" });
    try {
      expect(labels(entryItems(entry("a.txt"), [], handlers))).not.toContain("Share Link…");
      expect(labels(entryItems(entry("a.txt"), [], handlers))).not.toContain("Previous Versions…");
      const dir = labels(entryItems(entry("Photos", "dir"), [], handlers));
      expect(dir).toContain("Add to Sidebar");
      expect(dir).not.toContain("Share on Network…");
      expect(labels(entryItems(entry("Pinned", "dir"), [], handlers)).join("|")).not.toContain("—|—");
    } finally {
      setCurrentUser(null);
    }
  });

  it("offers Extract only for archives the server can unpack", () => {
    expect(labels(entryItems(entry("Trip.tar.gz"), [], handlers))).toContain("Extract Here");
    expect(labels(entryItems(entry("Trip.rar"), [], handlers))).not.toContain("Extract Here");
  });

  it("acts on the whole selection when the item is part of it", () => {
    const selected = [entry("a.txt"), entry("b.txt")];
    const items = entryItems(selected[0]!, selected, handlers);
    expect(labels(items)).toEqual(["Download", "—", "Duplicate", "Compress 2 Items", "—", "Copy", "Copy Paths", "Cut", "—", "Tags…", "—", "Move to Trash"]);
    const copyPaths = items.find((item) => item.kind !== "separator" && item.label === "Copy Paths");
    if (copyPaths && copyPaths.kind !== "separator") copyPaths.onSelect();
    expect(handlers.onCopyPaths).toHaveBeenCalledWith(selected);
    const trash = items.at(-1);
    if (trash && trash.kind !== "separator") trash.onSelect();
    expect(handlers.onTrash).toHaveBeenCalledWith(selected);
  });
});

describe("FileList", () => {
  it("renders columns, the sort direction and one row per item", () => {
    const html = renderToStaticMarkup(
      <FileList entries={[entry("Photos", "dir"), entry("a.txt")]} selection={selection} selected={[]} tapOpens={false} handlers={handlers} sort={{ key: "size", ascending: false }} onSort={vi.fn()} />,
    );
    expect(html).toContain("Date Modified");
    expect(html).toContain("Descending");
    expect(html).toContain('data-path="Docs/a.txt"');
    expect(html).toContain("2 KB");
    expect(html).toContain("—");
  });
});

describe("FolderBody", () => {
  const folder = (listing: Folder["listing"]): Folder => ({ listing, entries: [], query: "", deep: { active: false } }) as unknown as Folder;

  it("offers to create a missing favourite folder", () => {
    const html = renderToStaticMarkup(<FolderBody folder={folder({ status: "error", code: "not_found", reload: vi.fn() })} tapOpens={false} handlers={handlers} onCreateMissing={vi.fn()} />);
    expect(html).toContain("Create Folder");
  });

  it("shows retry for other errors and the empty state", () => {
    expect(renderToStaticMarkup(<FolderBody folder={folder({ status: "error", code: "network", reload: vi.fn() })} tapOpens={false} handlers={handlers} />)).toContain("Try again");
    expect(renderToStaticMarkup(<FolderBody folder={folder({ status: "ready", items: [], reload: vi.fn() })} tapOpens={false} handlers={handlers} />)).toContain("This folder is empty");
  });
});

describe("UploadRow", () => {
  const task = { id: 1, file: new File(["x"], "a.txt"), dir: "", sentBytes: 0, overwrite: false };

  it("asks to replace or skip on conflict", () => {
    const html = renderToStaticMarkup(<UploadRow task={{ ...task, status: "conflict" }} onCancel={vi.fn()} onResolve={vi.fn()} />);
    expect(html).toContain("Replace");
    expect(html).toContain("Skip");
    expect(html).not.toContain("Cancel upload");
  });

  it("shows progress while uploading", () => {
    const html = renderToStaticMarkup(<UploadRow task={{ ...task, status: "uploading" }} onCancel={vi.fn()} onResolve={vi.fn()} />);
    expect(html).toContain('role="progressbar"');
    expect(html).toContain("Cancel upload");
  });
});
