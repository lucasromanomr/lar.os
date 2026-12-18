// Pure rules of the container log viewer: which lines a search finds, how a line splits around
// what was found, the services a log has, and the text a download from memory holds.
import type { ViewLine } from "./logFeed";
import { logTarget } from "./logRows";

/** A piece of a line, found by the search or not. */
export type Piece = { text: string; hit: boolean };

/** Positions in `lines` of the lines whose text holds `query`, ignoring case; none for an empty query. */
export function matchingLines(lines: readonly ViewLine[], query: string): number[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [];
  return lines.flatMap((line, i) => ([line.text, logTarget(line), ...(line.fields ?? []).flatMap(({ key, value }) => [key, value])].some((text) => text.toLowerCase().includes(needle)) ? [i] : []));
}

/** `text` cut around every occurrence of `query`, ignoring case. */
export function highlight(text: string, query: string): Piece[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [{ text, hit: false }];
  const lower = text.toLowerCase();
  const pieces: Piece[] = [];
  let from = 0;
  for (let at = lower.indexOf(needle); at >= 0; at = lower.indexOf(needle, at + needle.length)) {
    if (at > from) pieces.push({ text: text.slice(from, at), hit: false });
    pieces.push({ text: text.slice(at, at + needle.length), hit: true });
    from = at + needle.length;
  }
  if (from < text.length) pieces.push({ text: text.slice(from), hit: false });
  return pieces;
}

/** The services that wrote to the log, in name order. */
export function services(lines: readonly ViewLine[]): string[] {
  return [...new Set(lines.map((l) => l.service).filter(Boolean))].sort();
}

/** The next match position after `current` going `step` (+1 or -1), wrapping around. */
export function stepMatch(current: number, count: number, step: 1 | -1): number {
  if (count === 0) return 0;
  return (((current + step) % count) + count) % count;
}
