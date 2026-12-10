import type { AppManifest } from "@/apps/types";

/** Apps whose translated name contains the query, ignoring case and accents. */
export function filterApps(apps: readonly AppManifest[], query: string, titleOf: (app: AppManifest) => string): AppManifest[] {
  const fold = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const q = fold(query.trim());
  return q ? apps.filter((app) => fold(titleOf(app)).includes(q)) : [...apps];
}
