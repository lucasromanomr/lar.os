import { useCallback, useEffect, useRef, useState } from "react";

export type Listing<T> =
  | { status: "loading"; items?: T[] }
  | { status: "ready"; items: T[] }
  | { status: "error"; code: string; items?: T[] };

type Result<T> = { key: string; request: string; items?: T[]; code?: string };

function errorCode(error: unknown): string {
  return typeof error === "object" && error !== null && "code" in error ? String(error.code) : "network";
}

/**
 * Loads `load()` whenever `key` changes and on `reload()`. While a reload of the same key runs,
 * the previous items stay available so the view does not flash. A `null` key loads nothing.
 * A change of `version` reloads the same key the same way (new data from outside, like an upload).
 */
export function useListing<T>(key: string | null, load: () => Promise<T[]>, version = 0): Listing<T> & { reload: () => void } {
  const [tick, setTick] = useState(0);
  const [result, setResult] = useState<Result<T>>({ key: "", request: "" });
  const loader = useRef(load);
  useEffect(() => {
    loader.current = load;
  });

  const request = key === null ? "" : `${key}#${version}#${tick}`;
  useEffect(() => {
    if (!request) return;
    let live = true;
    loader.current().then(
      (items) => live && setResult({ key: key ?? "", request, items }),
      (error: unknown) => live && setResult({ key: key ?? "", request, code: errorCode(error) }),
    );
    return () => {
      live = false;
    };
  }, [key, request]);

  const reload = useCallback(() => setTick((n) => n + 1), []);
  // Old items stay on screen only while the same key reloads, never under another folder.
  if (result.request !== request) return { status: "loading", items: result.key === key ? result.items : undefined, reload };
  if (result.code !== undefined) return { status: "error", code: result.code, reload };
  return { status: "ready", items: result.items ?? [], reload };
}
