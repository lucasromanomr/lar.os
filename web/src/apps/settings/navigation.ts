// Lets other parts of the UI (the ⌘K palette, a widget) open Settings at a given page.
// Each request carries a sequence number, so asking twice for the same page still works.

import { useSyncExternalStore } from "react";
import type { MessageKey } from "@/i18n";

export type SettingsRequest = { pageId: string | null; seq: number; anchor?: MessageKey };

let request: SettingsRequest = { pageId: null, seq: 0 };
const listeners = new Set<() => void>();

/** Asks Settings to show this page; the caller opens the Settings window itself. */
export function openSettingsPage(pageId: string, anchor?: MessageKey): void {
  request = { pageId, seq: request.seq + 1, ...(anchor && { anchor }) };
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useSettingsRequest(): SettingsRequest {
  return useSyncExternalStore(subscribe, () => request);
}
