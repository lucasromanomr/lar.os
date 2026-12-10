import { useCallback, useMemo, useState } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { getClip, pastePlan, setClip } from "../lib/clipboard";
import { errorText } from "../lib/messages";
import { parentPath } from "../lib/path";

/**
 * Copy, cut, paste, duplicate, compress and extract for one open folder. Steps run one after
 * the other so "copy" names are picked in order. `busy` names the running step for the toolbar;
 * the first failure goes to `setNotice`.
 */
export function useEntryOps(dir: string, reload: () => void, setNotice: (text: string) => void) {
  const [busy, setBusy] = useState<string | null>(null);

  const run = useCallback(
    async (label: string, steps: (() => Promise<unknown>)[]) => {
      if (steps.length === 0) return;
      setBusy(label);
      try {
        for (const step of steps) await step();
      } catch (error) {
        setNotice(errorText(error));
      }
      setBusy(null);
      reload();
    },
    [reload, setNotice],
  );

  const paste = useCallback(
    async (toDir: string = dir) => {
      const clip = getClip();
      if (!clip) return;
      const steps = pastePlan(clip, toDir).map((s) => () => (s.op === "copy" ? filesApi.copy(s.from, toDir) : filesApi.move(s.from, toDir)));
      if (clip.mode === "cut") setClip(null);
      await run(t("files.busy.paste"), steps);
    },
    [dir, run],
  );

  return useMemo(
    () => ({
      busy,
      copy: (entries: readonly FileEntry[]) => setClip({ mode: "copy", entries }),
      cut: (entries: readonly FileEntry[]) => setClip({ mode: "cut", entries }),
      paste,
      duplicate: (entries: readonly FileEntry[]) =>
        run(t("files.busy.duplicate"), entries.map((e) => () => filesApi.copy(e.path, parentPath(e.path)))),
      compress: (entries: readonly FileEntry[]) =>
        run(t("files.busy.compress"), [() => filesApi.compress(entries.map((e) => e.path))]),
      extract: (entry: FileEntry) => run(t("files.busy.extract"), [() => filesApi.extract(entry.path)]),
    }),
    [busy, paste, run],
  );
}

export type EntryOps = ReturnType<typeof useEntryOps>;
