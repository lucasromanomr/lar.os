import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError } from "@/api/client";
import type { FileEntry } from "@/api/files";
import { MAX_EDIT_BYTES, readWholeText, saveText, type SaveTextMode } from "@/api/fileText";

/** Where the editor's file stands. */
export type TextFileState =
  | { status: "loading" }
  | { status: "ready"; text: string }
  | { status: "failed"; code: string };

/**
 * Loads a text file for the editor and saves it back only over the version it loaded: a file
 * changed elsewhere sets `conflict` instead, and the person picks keep-mine or reload.
 */
export function useTextFile(entry: FileEntry) {
  const [state, setState] = useState<TextFileState>({ status: "loading" });
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [conflict, setConflict] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const saved = useRef("");
  const modified = useRef<string | null>(null);

  const tooLarge = entry.sizeBytes > MAX_EDIT_BYTES;
  const loading = state.status === "loading";
  useEffect(() => {
    if (tooLarge || !loading) return;
    let live = true;
    readWholeText(entry.path).then(
      (loaded) => {
        if (!live) return;
        saved.current = loaded.text;
        modified.current = loaded.modified;
        setDirty(false);
        setState({ status: "ready", text: loaded.text });
      },
      (cause: unknown) => live && setState({ status: "failed", code: cause instanceof ApiError ? cause.code : "read_failed" }),
    );
    return () => {
      live = false;
    };
  }, [entry.path, tooLarge, loading]);

  /** The editor reports every change; comparing keeps "Edited" off after an undo to the start. */
  const changed = useCallback((text: string) => setDirty(text !== saved.current), []);

  /** Saves `text`; resolves to whether it was written. */
  const save = useCallback(async (text: string, overwrite = false): Promise<boolean> => {
    const mode: SaveTextMode = overwrite || !modified.current ? "overwrite" : { expected: modified.current };
    setSaving(true);
    setError(null);
    try {
      const entryAfter = await saveText(entry.path, text, mode);
      saved.current = text;
      modified.current = entryAfter.modified;
      setDirty(false);
      setConflict(false);
      return true;
    } catch (cause) {
      if (cause instanceof ApiError && cause.code === "changed_elsewhere") setConflict(true);
      else setError(cause);
      return false;
    } finally {
      setSaving(false);
    }
  }, [entry.path]);

  const shown: TextFileState = tooLarge ? { status: "failed", code: "text_too_large" } : state;
  return { state: shown, dirty, saving, conflict, error, changed, save, reload: () => setState({ status: "loading" }), dismissConflict: () => setConflict(false) };
}

export type TextFile = ReturnType<typeof useTextFile>;
