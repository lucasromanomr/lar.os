// The system journal (Settings > Advanced): the LarOS service's log, the kernel's or the machine's.
import { request } from "./client";
import type { JournalEntryDto } from "./generated/JournalEntryDto";

export type { JournalEntryDto };
export type { JournalPriorityDto } from "./generated/JournalPriorityDto";

/** Which part of the journal to read. */
export type JournalSource = "lar" | "kernel" | "system";

export const journalApi = {
  /** The last `tail` entries, oldest first. */
  read: (source: JournalSource, tail: number) => request<JournalEntryDto[]>("GET", `/v1/system/logs?source=${source}&tail=${tail}`),
};

/** The last `tail` entries, then live ones, over SSE (`entry` events). Returns a function that closes the stream. */
export function followJournal(source: JournalSource, tail: number, onEntry: (entry: JournalEntryDto) => void, onError: () => void): () => void {
  const stream = new EventSource(`/api/v1/system/logs?source=${source}&tail=${tail}&follow=true`);
  stream.addEventListener("entry", (event) => onEntry(JSON.parse((event as MessageEvent<string>).data) as JournalEntryDto));
  stream.addEventListener("error", () => {
    stream.close();
    onError();
  });
  return () => stream.close();
}
