import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { ImportJob } from "@/api/imports";
import type { MenuItem } from "@/design";
import { DEFAULT_IMPORT } from "../../lib/imports";
import { backgroundItems } from "../folderMenus";
import { ImportForm } from "./ImportForm";
import { ImportRow, jobCounts } from "./ImportRow";

const job = (patch: Partial<ImportJob> = {}): ImportJob => ({
  id: 1, source: "Volumes/Camera", destination: "Media", mode: "copy", filter: "media", organize: "by-date", skipDuplicates: true,
  status: "running", filesTotal: 120, filesDone: 40, filesSkipped: 3, filesFailed: 1, bytesTotal: 1000, bytesDone: 400,
  currentFile: "Volumes/Camera/DCIM/IMG_0044.JPG", errors: ["Volumes/Camera/DCIM/IMG_0012.JPG: unreadable"],
  createdAt: "", startedAt: null, finishedAt: null, ...patch,
});
const labels = (items: MenuItem[]) => items.map((i) => (i.kind === "separator" ? "—" : i.label));

describe("jobCounts", () => {
  it("says how far the import got", () => {
    expect(jobCounts(job())).toBe("40 of 120 files · 3 skipped · 1 failed");
    expect(jobCounts(job({ filesTotal: 0, filesSkipped: 0, filesFailed: 0 }))).toBe("Looking for files…");
  });
});

describe("ImportRow", () => {
  it("shows progress, the current file, problems and Cancel while running", () => {
    const html = renderToStaticMarkup(<ImportRow job={job()} onCancel={vi.fn()} />);
    expect(html).toContain("Camera → Media");
    expect(html).toContain('aria-valuenow="40"');
    expect(html).toContain("IMG_0044.JPG");
    expect(html).toContain("Show problems (1)");
    expect(html).toContain('aria-label="Cancel import"');
  });

  it("shows the outcome without Cancel once finished", () => {
    const html = renderToStaticMarkup(<ImportRow job={job({ status: "done", errors: [], destination: "" })} onCancel={vi.fn()} />);
    expect(html).toContain("Camera → Home");
    expect(html).toContain("Done");
    expect(html).not.toContain("Cancel import");
    expect(html).not.toContain("progressbar");
  });
});

describe("ImportForm", () => {
  it("offers the favourites as destinations and explains moving", () => {
    const html = renderToStaticMarkup(<ImportForm options={{ ...DEFAULT_IMPORT, mode: "move" }} onChange={vi.fn()} />);
    expect(html).toContain("Import to");
    expect(html).toContain("Documents");
    expect(html).toContain("only after its copy is complete");
  });
});

describe("background menu", () => {
  const base = { onNewFolder: vi.fn(), onUpload: vi.fn(), onRefresh: vi.fn() };
  it("offers Import only where an import can start", () => {
    expect(labels(backgroundItems(base))[0]).toBe("New Folder");
    expect(labels(backgroundItems({ ...base, onImport: vi.fn() }))[0]).toBe("Import Photos…");
  });
});
