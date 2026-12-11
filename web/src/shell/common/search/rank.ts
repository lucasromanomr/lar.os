// Ranking for the ⌘K palette: how well a command matches what was typed.

/** Lower case without accents, so "configuracoes" finds "Configurações". */
export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase().trim();
}

/** The searchable part of a command: its visible title plus hidden synonyms. */
export type Searchable = { title: string; keywords?: readonly string[] };

const words = (text: string) => fold(text).split(/[^\p{L}\p{N}]+/u).filter(Boolean);

/**
 * 0 when the command does not match. Higher is better: the title starting with the query,
 * then a title word starting with it, then the title containing it, then a keyword. A query of
 * several words matches when each word starts some word of the title or keywords.
 */
export function matchScore(item: Searchable, query: string): number {
  const q = fold(query);
  if (!q) return 1;
  const title = fold(item.title);
  if (title.startsWith(q)) return 100;
  const titleWords = words(item.title);
  if (titleWords.some((w) => w.startsWith(q))) return 80;
  if (title.includes(q)) return 60;
  const keywordWords = (item.keywords ?? []).flatMap(words);
  if (keywordWords.some((w) => w.startsWith(q))) return 40;
  const all = [...titleWords, ...keywordWords];
  const parts = words(q);
  return parts.length > 1 && parts.every((p) => all.some((w) => w.startsWith(p))) ? 20 : 0;
}

/** Matching items, best first; ties keep their original order (apps before settings). */
export function rank<T extends Searchable>(items: readonly T[], query: string, limit = 8): T[] {
  return items
    .map((item, index) => ({ item, index, score: matchScore(item, query) }))
    .filter((entry) => entry.score > 0)
    .sort((a, b) => b.score - a.score || a.index - b.index)
    .slice(0, limit)
    .map((entry) => entry.item);
}
