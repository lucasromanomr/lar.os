import { useEffect, useState } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { useAsync } from "@/lib/useAsync";
import { isDeepSearch, searchParams, type SearchFilters } from "../lib/search";

/** Waits this long after the last key before asking the server. */
const TYPING_PAUSE_MS = 250;

/** State of a search through the subfolders. */
export type DeepSearch = { active: boolean; entries: FileEntry[] | undefined; loading: boolean; failed: boolean; truncated: boolean; reload: () => void };

/** Server search below `path` while the query asks for one, a short pause after typing stops. */
export function useDeepSearch(path: string, query: string, filters: SearchFilters): DeepSearch {
  const active = isDeepSearch(query, filters);
  const wanted = active ? searchParams(path, query, filters) : "";
  const [settled, setSettled] = useState(wanted);
  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(wanted), TYPING_PAUSE_MS);
    return () => window.clearTimeout(timer);
  }, [wanted]);
  const params = settled === wanted ? settled : "";
  const result = useAsync(`search\n${params}`, () => (params ? filesApi.search(params) : Promise.resolve(null)));
  const data = params ? result.data : undefined;
  return {
    active,
    entries: data?.entries,
    loading: active && (!params || result.loading),
    failed: active && result.failed,
    truncated: data?.truncated ?? false,
    reload: result.reload,
  };
}
