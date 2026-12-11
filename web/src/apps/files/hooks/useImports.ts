import { useCallback, useEffect, useRef, useState } from "react";
import { isAdmin } from "@/auth/currentUser";
import { canStreamImports, importsApi, streamImport, type ImportJob, type NewImport } from "@/api/imports";
import { isOpen, upsertJob } from "../lib/imports";

/** Import jobs shown in the corner panel, with live progress for the open ones. */
export type Imports = {
  jobs: ImportJob[];
  start: (request: NewImport) => Promise<void>;
  cancel: (id: number) => void;
  /** Hides finished jobs from the panel (they stay in the server's history). */
  clear: () => void;
};

// A broken stream (not the normal end) is retried after this pause, so a server restart does not spin.
const RETRY_MS = 2000;

/**
 * Loads the jobs still open when the app opens, follows each open job over SSE and reports a
 * finished one through `onFinished(destination)` so the folder on screen can reload.
 */
export function useImports(onFinished: (destination: string) => void): Imports {
  const [jobs, setJobs] = useState<ImportJob[]>([]);
  const streams = useRef(new Map<number, () => void>());
  const ended = useRef(new Set<number>());
  const finished = useRef(onFinished);
  useEffect(() => {
    finished.current = onFinished;
  });

  const upsert = useCallback((job: ImportJob) => {
    setJobs((list) => upsertJob(list, job));
    if (isOpen(job) || ended.current.has(job.id)) return;
    ended.current.add(job.id);
    finished.current(job.destination);
  }, []);

  useEffect(() => {
    let live = true;
    // Imports are the administrators' (members have no drives to import from).
    if (isAdmin()) importsApi.list().then((list) => live && setJobs(list.filter(isOpen)), () => {});
    return () => {
      live = false;
    };
  }, []);

  useEffect(() => {
    if (!canStreamImports) return;
    const open = new Set(jobs.filter(isOpen).map((job) => job.id));
    for (const [id, close] of streams.current) {
      if (!open.has(id)) {
        close();
        streams.current.delete(id);
      }
    }
    for (const id of open) {
      if (streams.current.has(id)) continue;
      const close = streamImport(id, upsert, () => {
        if (ended.current.has(id)) return;
        // The stream broke before the final state: after a pause, read the job again; while it
        // is still open, the next render opens a new stream.
        setTimeout(() => {
          streams.current.delete(id);
          importsApi.list().then((list) => list.filter((job) => job.id === id).forEach(upsert), () => {});
        }, RETRY_MS);
      });
      streams.current.set(id, close);
    }
  }, [jobs, upsert]);

  useEffect(() => {
    const all = streams.current;
    return () => {
      for (const close of all.values()) close();
      all.clear();
    };
  }, []);

  const start = useCallback(async (request: NewImport) => upsert(await importsApi.create(request)), [upsert]);
  const cancel = useCallback((id: number) => void importsApi.cancel(id).catch(() => {}), []);
  const clear = useCallback(() => setJobs((list) => list.filter(isOpen)), []);
  return { jobs, start, cancel, clear };
}
