// Files API: thin wrappers over `/api/v1/files` (see docs/features/files.md).
import { ApiError, request } from "./client";
import type { EntryDto } from "./generated/EntryDto";
import type { EntryInfoDto } from "./generated/EntryInfoDto";
import type { FileIdentityDto } from "./generated/FileIdentityDto";
import type { FileIndexDto } from "./generated/FileIndexDto";
import type { FolderTagsDto } from "./generated/FolderTagsDto";
import type { ListingDto } from "./generated/ListingDto";
import type { SearchResultDto } from "./generated/SearchResultDto";
import type { SidebarDto } from "./generated/SidebarDto";
import type { TrashedDto } from "./generated/TrashedDto";
import type { TrashItemDto } from "./generated/TrashItemDto";
import { sameSpace, spaceQuery, splitSpace, withSpace } from "./spaces";
import { sendWithProgress } from "./xhr";

export type { EntryDto as FileEntry } from "./generated/EntryDto";
export type { EntryKindDto as FileKind } from "./generated/EntryKindDto";
export type { TrashItemDto as TrashItem } from "./generated/TrashItemDto";
export type { EntryInfoDto as EntryInfo } from "./generated/EntryInfoDto";
export type { FileIdentityDto as FileIdentity } from "./generated/FileIdentityDto";
export type { FileIndexDto as FileIndex } from "./generated/FileIndexDto";

const q = encodeURIComponent;

/** Calls the server in the shared folder `path` is in, and puts that folder back in the answer. */
function inSpace<T>(path: string, call: (path: string, space: string) => Promise<T>): Promise<T> {
  const { space, path: rest } = splitSpace(path);
  return call(rest, spaceQuery(space)).then((answer) => withSpace(space, answer));
}

/** Like `inSpace` for actions on several paths, which must all be in the same place. */
function inOneSpace<T>(paths: readonly string[], call: (paths: string[], space: string) => Promise<T>): Promise<T> {
  const same = sameSpace(paths);
  if (!same) return Promise.reject(new ApiError(400, "files_cross_space", "items cannot move between shared folders"));
  return call(same.paths, spaceQuery(same.space)).then((answer) => withSpace(same.space, answer));
}

/** `?space=<id>` alone, for routes without other parameters. */
const only = (space: string) => (space ? `?${space.slice(1)}` : "");

export const filesApi = {
  list: (path: string) => inSpace(path, (p, s) => request<ListingDto>("GET", `/v1/files/list?path=${q(p)}${s}`)),
  mkdir: (path: string) => inSpace(path, (p, s) => request<EntryDto>("POST", `/v1/files/mkdir${only(s)}`, { path: p })),
  rename: (path: string, newName: string) =>
    inSpace(path, (p, s) => request<EntryDto>("POST", `/v1/files/rename${only(s)}`, { path: p, newName })),
  move: (from: string, toDir: string) =>
    inOneSpace([from, toDir], ([f, d], s) => request<EntryDto>("POST", `/v1/files/move${only(s)}`, { from: f, toDir: d })),
  /** Copies into `toDir`; a taken name becomes "name copy". `toDir` = own folder duplicates. */
  copy: (from: string, toDir: string) =>
    inOneSpace([from, toDir], ([f, d], s) => request<EntryDto>("POST", `/v1/files/copy${only(s)}`, { from: f, toDir: d })),
  /** Zips siblings into "<name>.zip" or "Archive.zip" next to them. */
  compress: (paths: string[]) => inOneSpace(paths, (ps, s) => request<EntryDto>("POST", `/v1/files/compress${only(s)}`, { paths: ps })),
  /** Unpacks a .zip, .tar or .tar.gz into a new folder next to it. */
  extract: (path: string) => inSpace(path, (p, s) => request<EntryDto>("POST", `/v1/files/extract${only(s)}`, { path: p })),
  /** Pinned sidebar folders; `places` is null until first changed (show the defaults). */
  sidebar: () => request<SidebarDto>("GET", "/v1/files/sidebar"),
  setSidebar: (places: string[]) => request<SidebarDto>("PUT", "/v1/files/sidebar", { places }),
  info: (path: string) => inSpace(path, (p, s) => request<EntryInfoDto>("GET", `/v1/files/info?path=${q(p)}${s}`)),
  /** What a file holds by its first bytes, for "Open With". */
  identify: (path: string) => inSpace(path, (p, s) => request<FileIdentityDto>("GET", `/v1/files/identify?path=${q(p)}${s}`)),
  /** Items below a folder whose names match; `params` from `searchParams` in the Files app. */
  search: (params: string) => {
    const query = new URLSearchParams(params);
    return inSpace(query.get("path") ?? "", (p, s) => {
      query.set("path", p);
      return request<SearchResultDto>("GET", `/v1/files/search?${query}${s}`);
    });
  },
  /** The file index behind the search (Settings › Files). */
  index: () => request<FileIndexDto>("GET", "/v1/files/index"),
  /** Off forgets every item; on starts a pass. */
  setIndex: (enabled: boolean) => request<FileIndexDto>("PUT", "/v1/files/index", { enabled }),
  /** Asks for a pass now ("Update now"). */
  refreshIndex: () => request<void>("POST", "/v1/files/index/refresh"),
  /** The tagged items directly inside `dir`. */
  folderTags: (dir: string) => inSpace(dir, (p, s) => request<FolderTagsDto>("GET", `/v1/files/tags?path=${q(p)}${s}`)),
  /** Replaces an item's tags; `[]` removes them. */
  setTags: (path: string, tags: readonly string[]) =>
    inSpace(path, (p, s) => request<void>("PUT", `/v1/files/tags${only(s)}`, { path: p, tags })),
  /** Every item of one colour below `dir`. */
  tagged: (dir: string, color: string) =>
    inSpace(dir, (p, s) => request<SearchResultDto>("GET", `/v1/files/tagged?path=${q(p)}&color=${q(color)}${s}`)),
  trash: (path: string) => inSpace(path, (p, s) => request<TrashedDto>("POST", `/v1/files/trash${only(s)}`, { path: p })),
  trashList: () => request<TrashItemDto[]>("GET", "/v1/files/trash"),
  restore: (id: number) => request<EntryDto>("POST", `/v1/files/trash/${id}/restore`),
  deleteForever: (id: number) => request<void>("DELETE", `/v1/files/trash/${id}`),
};

/** URL that downloads a file; `inline` asks the server to show it (image preview). */
export function downloadUrl(path: string, inline = false): string {
  const { space, path: rest } = splitSpace(path);
  return `/api/v1/files/download?path=${q(rest)}${inline ? "&inline=1" : ""}${spaceQuery(space)}`;
}

/** PNG of a PDF's first page (`docs/features/pdf-thumbnails.md`). */
export function thumbnailUrl(path: string): string {
  const { space, path: rest } = splitSpace(path);
  return `/api/v1/files/thumbnail?path=${q(rest)}${spaceQuery(space)}`;
}

export type UploadOptions = {
  overwrite?: boolean;
  signal?: AbortSignal;
  onProgress?: (sentBytes: number) => void;
};

/**
 * Streams one file into `dir` in a single request, with progress.
 * Rejects with ApiError (code `conflict` when the name exists, `aborted` when cancelled).
 */
export function uploadFile(dir: string, file: File, options: UploadOptions = {}): Promise<EntryDto> {
  const { overwrite, ...progress } = options;
  const { space, path } = splitSpace(dir);
  const url = `/api/v1/files/upload?dir=${q(path)}&name=${q(file.name)}${overwrite ? "&overwrite=1" : ""}${spaceQuery(space)}`;
  return sendWithProgress<EntryDto>("POST", url, file, progress).then((entry) => withSpace(space, entry));
}
