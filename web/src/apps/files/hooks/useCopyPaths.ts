import { useState } from "react";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { selectedPaths } from "../lib/selection";
import { useNotice } from "./useNotice";

/** Write plain text to the system clipboard without replacing any pending file operation. */
export function useCopyPaths(onError: (text: string) => void) {
  const [manual, setManual] = useState<string | null>(null);
  const [copied, setCopied] = useNotice(2200);
  const copyPaths = async (entries: readonly FileEntry[]) => {
    setCopied(null);
    const text = selectedPaths(entries);
    if (!text) return onError(t("files.selection.invalid"));
    try {
      await navigator.clipboard.writeText(text);
      setCopied(t(entries.length === 1 ? "files.selection.copied" : "files.selection.copiedMany"));
    } catch {
      setManual(text);
    }
  };
  return { copyPaths, copied, manual, dismiss: () => setManual(null) };
}
