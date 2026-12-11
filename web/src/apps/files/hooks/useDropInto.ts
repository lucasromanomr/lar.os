import { useCallback, useMemo } from "react";
import { filesApi } from "@/api/files";
import { isReadOnlyPath } from "@/api/spaces";
import type { DropTarget } from "@/design";
import { draggedEntries, dropPlan, endDrag, canDropInto } from "../lib/dragStore";
import { errorText } from "../lib/messages";

/**
 * Drop targets for items dragged inside Files: any folder (move, or copy with Option/Alt) and
 * the Trash. Steps run one after the other; the first failure goes to `setNotice`, and
 * `changed` refreshes the open folder.
 */
export function useDropInto(setNotice: (text: string) => void, changed: () => void) {
  const run = useCallback(
    async (steps: (() => Promise<unknown>)[]) => {
      endDrag();
      try {
        for (const step of steps) await step();
      } catch (error) {
        setNotice(errorText(error));
      }
      changed();
    },
    [setNotice, changed],
  );

  return useMemo(() => {
    const folder = (dir: string): DropTarget => ({
      // A folder shared read only takes nothing.
      accepts: () => !isReadOnlyPath(dir) && canDropInto(dir),
      onDrop: (copy) => void run(dropPlan(dir, copy).map((s) => () => (s.op === "copy" ? filesApi.copy(s.from, dir) : filesApi.move(s.from, dir)))),
    });
    const trash: DropTarget = {
      accepts: () => draggedEntries()?.every((e) => !isReadOnlyPath(e.path)) === true,
      onDrop: () => void run((draggedEntries() ?? []).map((e) => () => filesApi.trash(e.path))),
    };
    return { folder, trash };
  }, [run]);
}

export type DropInto = ReturnType<typeof useDropInto>;
