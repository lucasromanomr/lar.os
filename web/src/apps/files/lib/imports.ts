// Rules for the import screens: where an import can start, the request, and progress numbers.
import type { ImportJob, NewImport } from "@/api/imports";

/** Options picked in the import dialog. */
export type ImportOptions = Omit<NewImport, "source">;

export const DEFAULT_IMPORT: ImportOptions = { destination: "Media", mode: "copy", filter: "media", organize: "by-date", skipDuplicates: true };

/** Imports start from a mounted volume or a folder inside one (`Volumes/<name>/...`). */
export function canImportFrom(path: string): boolean {
  const [top, volume] = path.split("/");
  return top === "Volumes" && Boolean(volume);
}

export function toImportRequest(source: string, options: ImportOptions): NewImport {
  return { source, ...options };
}

/** Queued or running: still worth following. */
export function isOpen(job: Pick<ImportJob, "status">): boolean {
  return job.status === "queued" || job.status === "running";
}

/** Bytes are the better measure (one video weighs as much as hundreds of photos). */
export function jobPercent(job: Pick<ImportJob, "bytesDone" | "bytesTotal" | "status">): number {
  if (job.status === "done") return 100;
  if (job.bytesTotal <= 0) return 0;
  return Math.min(100, Math.round((job.bytesDone / job.bytesTotal) * 100));
}

/** Puts `job` in the list, replacing the same id, newest first. */
export function upsertJob(jobs: readonly ImportJob[], job: ImportJob): ImportJob[] {
  return [job, ...jobs.filter((j) => j.id !== job.id)].sort((a, b) => b.id - a.id);
}

/** The file name of the path being copied, for a short status line. */
export function currentName(job: Pick<ImportJob, "currentFile">): string | null {
  return job.currentFile ? (job.currentFile.split("/").at(-1) ?? null) : null;
}
