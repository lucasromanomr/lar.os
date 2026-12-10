import { useCallback, useState } from "react";
import { filesApi, type TrashItem } from "@/api/files";
import { errorText } from "../lib/messages";
import { useListing } from "./useListing";

export type TrashConfirm = { mode: "one"; item: TrashItem } | { mode: "all" } | null;

/** The Trash listing and its actions: put back, delete one, empty all. */
export function useTrash(setNotice: (text: string) => void) {
  const listing = useListing<TrashItem>("trash", filesApi.trashList);
  const [confirm, setConfirm] = useState<TrashConfirm>(null);
  const { reload } = listing;

  const run = useCallback(
    async (calls: Array<Promise<unknown>>) => {
      const failed = (await Promise.allSettled(calls)).find((r) => r.status === "rejected");
      if (failed) setNotice(errorText(failed.reason));
      reload();
    },
    [reload, setNotice],
  );

  const restore = useCallback((item: TrashItem) => void run([filesApi.restore(item.id)]), [run]);
  const remove = useCallback((item: TrashItem) => void run([filesApi.deleteForever(item.id)]), [run]);
  const empty = useCallback(() => void run((listing.items ?? []).map((i) => filesApi.deleteForever(i.id))), [run, listing.items]);

  return { listing, confirm, setConfirm, restore, remove, empty };
}

export type Trash = ReturnType<typeof useTrash>;
