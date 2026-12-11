import { t, type MessageKey } from "@/i18n";
import type { Location } from "./history";
import { spaceName, splitSpace } from "@/api/spaces";
import { baseName } from "./path";

/** Sidebar favourites: folders under the files root, created on first use. */
export const FAVORITES: ReadonlyArray<{ path: string; label: MessageKey }> = [
  { path: "", label: "files.home" },
  { path: "Documents", label: "files.documents" },
  { path: "Downloads", label: "files.downloads" },
  { path: "Media", label: "files.media" },
];

export function isFavorite(path: string): boolean {
  return FAVORITES.some((f) => f.path === path);
}

/** Display name of a location: the favourite's translated name, else the folder's own. */
export function locationTitle(location: Location): string {
  if (location.kind === "trash") return t("files.trash");
  if (location.kind === "links") return t("files.links.title");
  if (location.kind === "cloud") return t("files.cloud.title");
  if (location.kind === "recents") return t("files.recents.title");
  if (location.kind === "tag") return t(`files.tags.${location.color}`);
  const { space, path } = splitSpace(location.path);
  if (space !== null && path === "") return spaceName(space);
  const favorite = FAVORITES.find((f) => f.path === location.path);
  return favorite ? t(favorite.label) : baseName(location.path);
}
