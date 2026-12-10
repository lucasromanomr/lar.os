import { describe, expect, it } from "vitest";
import type { ImportJob } from "@/api/imports";
import { canImportFrom, currentName, DEFAULT_IMPORT, isOpen, jobPercent, toImportRequest, upsertJob } from "./imports";

const job = (id: number, patch: Partial<ImportJob> = {}): ImportJob => ({
  id, source: "Volumes/Camera", destination: "Media", mode: "copy", filter: "media", organize: "by-date", skipDuplicates: true,
  status: "running", filesTotal: 10, filesDone: 4, filesSkipped: 0, filesFailed: 0, bytesTotal: 1000, bytesDone: 250,
  currentFile: "Volumes/Camera/DCIM/100/IMG_1.JPG", errors: [], createdAt: "", startedAt: null, finishedAt: null, ...patch,
});

describe("canImportFrom", () => {
  it("accepts a volume and folders inside it", () => {
    expect(canImportFrom("Volumes/Camera")).toBe(true);
    expect(canImportFrom("Volumes/Camera/DCIM")).toBe(true);
  });

  it("rejects everything else", () => {
    expect(canImportFrom("Volumes")).toBe(false);
    expect(canImportFrom("")).toBe(false);
    expect(canImportFrom("Media/Volumes/x")).toBe(false);
  });
});

describe("import jobs", () => {
  it("builds the request from the dialog options", () => {
    expect(toImportRequest("Volumes/Camera", DEFAULT_IMPORT)).toEqual({ source: "Volumes/Camera", ...DEFAULT_IMPORT });
  });

  it("knows which jobs are still open", () => {
    expect(isOpen(job(1, { status: "queued" }))).toBe(true);
    expect(isOpen(job(1, { status: "running" }))).toBe(true);
    expect(isOpen(job(1, { status: "cancelled" }))).toBe(false);
  });

  it("measures progress in bytes and caps it", () => {
    expect(jobPercent(job(1))).toBe(25);
    expect(jobPercent(job(1, { bytesTotal: 0 }))).toBe(0);
    expect(jobPercent(job(1, { bytesDone: 2000 }))).toBe(100);
    expect(jobPercent(job(1, { status: "done", bytesTotal: 0 }))).toBe(100);
  });

  it("replaces a job by id, newest first", () => {
    const list = upsertJob([job(2), job(1)], job(1, { filesDone: 9 }));
    expect(list.map((j) => [j.id, j.filesDone])).toEqual([[2, 4], [1, 9]]);
    expect(upsertJob(list, job(3)).map((j) => j.id)).toEqual([3, 2, 1]);
  });

  it("shows only the file name of the current file", () => {
    expect(currentName(job(1))).toBe("IMG_1.JPG");
    expect(currentName(job(1, { currentFile: null }))).toBeNull();
  });
});
