import { useCallback, useEffect, useMemo, useReducer, useRef } from "react";
import { ApiError } from "@/api/client";
import { filesApi, uploadFile } from "@/api/files";
import type { FolderContents } from "../lib/dropped";
import { planFolderUpload } from "../lib/folderUpload";
import { RESUMABLE_FROM_BYTES, uploadResumable } from "../lib/resumableUpload";
import { nextUpload, uploadsReducer } from "../lib/uploads";

const CLEAR_AFTER_MS = 5000;

/** Upload queue: add files or whole folders, and files go to the server one by one. `onUploaded` gets the folder. */
export function useUploads(onUploaded: (dir: string) => void) {
  const [tasks, dispatch] = useReducer(uploadsReducer, []);
  const nextId = useRef(1);
  const attempts = useRef(new Set<string>());
  const controllers = useRef(new Map<number, AbortController>());
  const uploaded = useRef(onUploaded);
  useEffect(() => {
    uploaded.current = onUploaded;
  });

  const next = nextUpload(tasks);
  useEffect(() => {
    if (!next) return;
    const attempt = `${next.id}:${next.overwrite}`;
    if (attempts.current.has(attempt)) return;
    attempts.current.add(attempt);
    const controller = new AbortController();
    controllers.current.set(next.id, controller);
    dispatch({ type: "start", id: next.id });
    const options = {
      overwrite: next.overwrite,
      signal: controller.signal,
      onProgress: (sentBytes: number) => dispatch({ type: "progress", id: next.id, sentBytes }),
      onRetry: () => dispatch({ type: "retrying", id: next.id }),
    };
    // Large files go in parts so a dropped connection costs one part, not the whole file.
    const send = next.file.size >= RESUMABLE_FROM_BYTES ? uploadResumable : uploadFile;
    send(next.dir, next.file, options)
      .then(() => {
        dispatch({ type: "done", id: next.id });
        uploaded.current(next.dir);
      })
      .catch((error: unknown) => {
        const code = error instanceof ApiError ? error.code : "";
        dispatch({ type: code === "conflict" ? "conflict" : code === "aborted" ? "cancel" : "failed", id: next.id });
      })
      .finally(() => {
        controllers.current.delete(next.id);
        attempts.current.delete(attempt);
      });
  }, [next]);

  // The queue lives with the app: closing it cancels what is still being sent.
  useEffect(() => {
    const live = controllers.current;
    return () => live.forEach((controller) => controller.abort());
  }, []);

  // A batch that ended without problems tidies itself away after a moment.
  const allDone = tasks.length > 0 && tasks.every((t) => t.status === "done" || t.status === "cancelled");
  useEffect(() => {
    if (!allDone) return;
    const timer = setTimeout(() => dispatch({ type: "clear" }), CLEAR_AFTER_MS);
    return () => clearTimeout(timer);
  }, [allDone]);

  const add = useCallback((files: readonly File[], dir: string) => {
    if (files.length === 0) return;
    dispatch({ type: "add", files, dir, firstId: nextId.current });
    nextId.current += files.length;
  }, []);

  /** Creates the folder tree inside `dir` (merging into folders that already exist), then queues its files. */
  const addFolder = useCallback(async (contents: FolderContents, dir: string) => {
    const plan = planFolderUpload(contents, dir);
    for (const path of plan.dirs) {
      await filesApi.mkdir(path).catch((error: unknown) => {
        if (!(error instanceof ApiError && error.code === "conflict")) throw error;
      });
    }
    uploaded.current(dir);
    for (const group of plan.groups) add(group.files, group.dir);
  }, [add]);

  const cancel = useCallback((id: number) => {
    controllers.current.get(id)?.abort();
    dispatch({ type: "cancel", id });
  }, []);

  const resolve = useCallback((id: number, overwrite: boolean) => dispatch({ type: "resolve", id, overwrite }), []);
  const clear = useCallback(() => dispatch({ type: "clear" }), []);

  return useMemo(() => ({ tasks, add, addFolder, cancel, resolve, clear }), [tasks, add, addFolder, cancel, resolve, clear]);
}

export type Uploads = ReturnType<typeof useUploads>;
