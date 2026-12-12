import { useMemo } from "react";
import { type AppDto, storeApi } from "@/api/apps";
import { filesApi } from "@/api/files";
import { visibleApps } from "@/apps/registry";
import { installedByStoreId } from "@/apps/store/logic";
import { activeJob, type JobsByApp } from "@/lib/appJobs/jobs";
import { useAsync } from "@/lib/useAsync";
import { useDebounced } from "@/lib/useDebounced";
import type { Command } from "./commands";
import { fileCommands, searchesServer, storeCommands } from "./remoteCommands";

/** Server results of the global search, by group; `loading` while an answer is on its way. */
export type RemoteResults = { store: Command[]; files: Command[]; loading: boolean };

const none = () => Promise.resolve([]);

/**
 * Asks the Store and the files search for `query` once typing pauses. Each group is asked only
 * when the user may open its app; a failed answer leaves the group empty, so local results
 * still work while the server is busy or offline. Answers for older text are dropped.
 */
export function useRemoteSearch(query: string, installed: readonly AppDto[], jobs?: JobsByApp): RemoteResults {
  const term = useDebounced(query.trim(), 250);
  const on = searchesServer(term);
  const allowed = new Set(visibleApps().map((app) => app.id));
  const askStore = on && allowed.has("store");
  const askFiles = on && allowed.has("files");
  const store = useAsync(`search:store:${askStore ? term : ""}`, askStore ? () => storeApi.apps({ q: term }) : none);
  const files = useAsync(`search:files:${askFiles ? term : ""}`, askFiles ? () => filesApi.search(new URLSearchParams({ path: "", q: term }).toString()).then((r) => r.entries) : none);
  const ids = useMemo(() => {
    const known = new Set(installedByStoreId(installed).keys());
    if (jobs) for (const id of jobs.keys()) if (activeJob(jobs, id)?.kind === "install") known.add(id);
    return known;
  }, [installed, jobs]);
  const storeData = store.data;
  const filesData = files.data;
  const shown = searchesServer(query);
  return useMemo(
    () => ({
      store: shown ? storeCommands(storeData ?? [], ids) : [],
      files: shown ? fileCommands(filesData ?? []) : [],
      loading: shown && (query.trim() !== term || (askStore && store.loading) || (askFiles && files.loading)),
    }),
    [shown, storeData, filesData, ids, query, term, askStore, askFiles, store.loading, files.loading],
  );
}
