// Community stores in the CasaOS layout that LarOS suggests adding. They are run by other
// people: the Sources page says so, and their apps go through the usual install checks.

/** A store the Sources page offers to add with one tap. */
export type SuggestedSource = { name: string; url: string; /** Translation key of its one-line description. */ about: "apps.store.sources.bigbear" | "apps.store.sources.linuxserver" };

export const SUGGESTED: readonly SuggestedSource[] = [
  { name: "Big Bear", url: "https://github.com/bigbeartechworld/big-bear-casaos/archive/refs/heads/master.zip", about: "apps.store.sources.bigbear" },
  { name: "LinuxServer", url: "https://casaos-appstore.paodayag.dev/linuxserver.zip", about: "apps.store.sources.linuxserver" },
];

/** Suggestions not added yet (matched by address). */
export function notAdded(suggested: readonly SuggestedSource[], urls: readonly string[]): SuggestedSource[] {
  return suggested.filter((s) => !urls.includes(s.url));
}

/** Sources by id. */
export function sourcesById<T extends { id: string }>(sources: readonly T[]): Map<string, T> {
  return new Map(sources.map((s) => [s.id, s]));
}
