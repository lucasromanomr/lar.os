/** Items whose name contains the query, ignoring case and accents. */
export function filterApps<T>(items: readonly T[], query: string, titleOf: (item: T) => string): T[] {
  const fold = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const q = fold(query.trim());
  return q ? items.filter((item) => fold(titleOf(item)).includes(q)) : [...items];
}
