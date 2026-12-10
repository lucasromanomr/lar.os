import { useCallback, useEffect, useRef, useState } from "react";

export type Listing<T> =
  | { status: "loading"; items?: T[] }
  | { status: "ready"; items: T[] }
  | { status: "error"; code: string; items?: T[] };

type Result<T> = { request: string; items?: T[]; code?: string };

function errorCode(error: unknown): string {
  return typeof error === "object" && error !== null && "code" in error ? String(error.code) : "network";
}

/**
 * Loads `load()` whenever `key` changes and on `reload()`. While a new load runs, the previous
 * items stay available so the view does not flash. A `null` key loads nothing.
 */
export function useListing<T>(key: string | null, load: () => Promise<T[]>): Listing<T> & { reload: () => void } {
  const [tick, setTick] = useState(0);
  const [result, setResult] = useState<Result<T>>({ request: "" });
  const loader = useRef(load);
  useEffect(() => {
    loader.current = load;
  });

  const request = key === null ? "" : `${key}#${tick}`;
  useEffect(() => {
    if (!request) return;
    let live = true;
    loader.current().then(
      (items) => live && setResult({ request, items }),
      (error: unknown) => live && setResult({ request, code: errorCode(error) }),
    );
    return () => {
      live = false;
    };
  }, [request]);

  const reload = useCallback(() => setTick((n) => n + 1), []);
  if (result.request !== request) return { status: "loading", items: result.items, reload };
  if (result.code !== undefined) return { status: "error", code: result.code, reload };
  return { status: "ready", items: result.items ?? [], reload };
}
