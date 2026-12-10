// Files API: thin wrappers over `/api/v1/files` (see docs/features/files.md).
import { ApiError, notifyUnauthorized, request } from "./client";
import type { EntryDto } from "./generated/EntryDto";
import type { EntryInfoDto } from "./generated/EntryInfoDto";
import type { FileIdentityDto } from "./generated/FileIdentityDto";
import type { FolderTagsDto } from "./generated/FolderTagsDto";
import type { ListingDto } from "./generated/ListingDto";
import type { SearchResultDto } from "./generated/SearchResultDto";
import type { SidebarDto } from "./generated/SidebarDto";
import type { TrashedDto } from "./generated/TrashedDto";
import type { TrashItemDto } from "./generated/TrashItemDto";

export type { EntryDto as FileEntry } from "./generated/EntryDto";
export type { EntryKindDto as FileKind } from "./generated/EntryKindDto";
export type { TrashItemDto as TrashItem } from "./generated/TrashItemDto";
export type { EntryInfoDto as EntryInfo } from "./generated/EntryInfoDto";
export type { FileIdentityDto as FileIdentity } from "./generated/FileIdentityDto";

const q = encodeURIComponent;

export const filesApi = {
  list: (path: string) => request<ListingDto>("GET", `/v1/files/list?path=${q(path)}`),
  mkdir: (path: string) => request<EntryDto>("POST", "/v1/files/mkdir", { path }),
  rename: (path: string, newName: string) => request<EntryDto>("POST", "/v1/files/rename", { path, newName }),
  move: (from: string, toDir: string) => request<EntryDto>("POST", "/v1/files/move", { from, toDir }),
  /** Copies into `toDir`; a taken name becomes "name copy". `toDir` = own folder duplicates. */
  copy: (from: string, toDir: string) => request<EntryDto>("POST", "/v1/files/copy", { from, toDir }),
  /** Zips siblings into "<name>.zip" or "Archive.zip" next to them. */
  compress: (paths: string[]) => request<EntryDto>("POST", "/v1/files/compress", { paths }),
  /** Unpacks a .zip, .tar or .tar.gz into a new folder next to it. */
  extract: (path: string) => request<EntryDto>("POST", "/v1/files/extract", { path }),
  /** Pinned sidebar folders; `places` is null until first changed (show the defaults). */
  sidebar: () => request<SidebarDto>("GET", "/v1/files/sidebar"),
  setSidebar: (places: string[]) => request<SidebarDto>("PUT", "/v1/files/sidebar", { places }),
  info: (path: string) => request<EntryInfoDto>("GET", `/v1/files/info?path=${q(path)}`),
  /** What a file holds by its first bytes, for "Open With". */
  identify: (path: string) => request<FileIdentityDto>("GET", `/v1/files/identify?path=${q(path)}`),
  /** Items below a folder whose names match; `params` from `searchParams` in the Files app. */
  search: (params: string) => request<SearchResultDto>("GET", `/v1/files/search?${params}`),
  /** The tagged items directly inside `dir`. */
  folderTags: (dir: string) => request<FolderTagsDto>("GET", `/v1/files/tags?path=${q(dir)}`),
  /** Replaces an item's tags; `[]` removes them. */
  setTags: (path: string, tags: readonly string[]) => request<void>("PUT", "/v1/files/tags", { path, tags }),
  /** Every item of one colour below `dir`. */
  tagged: (dir: string, color: string) => request<SearchResultDto>("GET", `/v1/files/tagged?path=${q(dir)}&color=${q(color)}`),
  trash: (path: string) => request<TrashedDto>("POST", "/v1/files/trash", { path }),
  trashList: () => request<TrashItemDto[]>("GET", "/v1/files/trash"),
  restore: (id: number) => request<EntryDto>("POST", `/v1/files/trash/${id}/restore`),
  deleteForever: (id: number) => request<void>("DELETE", `/v1/files/trash/${id}`),
};

/** URL that downloads a file; `inline` asks the server to show it (image preview). */
export function downloadUrl(path: string, inline = false): string {
  return `/api/v1/files/download?path=${q(path)}${inline ? "&inline=1" : ""}`;
}

/** PNG of a PDF's first page (`docs/features/pdf-thumbnails.md`). */
export function thumbnailUrl(path: string): string {
  return `/api/v1/files/thumbnail?path=${q(path)}`;
}

export type UploadOptions = {
  overwrite?: boolean;
  signal?: AbortSignal;
  onProgress?: (sentBytes: number) => void;
};

/**
 * Streams one file into `dir`. Uses XMLHttpRequest because `fetch` has no upload progress.
 * Rejects with ApiError (code `conflict` when the name exists, `aborted` when cancelled).
 */
export function uploadFile(dir: string, file: File, options: UploadOptions = {}): Promise<EntryDto> {
  const { overwrite, signal, onProgress } = options;
  const url = `/api/v1/files/upload?dir=${q(dir)}&name=${q(file.name)}${overwrite ? "&overwrite=1" : ""}`;
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("POST", url);
    xhr.responseType = "json";
    xhr.setRequestHeader("Content-Type", "application/octet-stream");
    xhr.upload.onprogress = (event) => onProgress?.(event.loaded);
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) return resolve(xhr.response as EntryDto);
      // An expired session goes back to sign-in, as with every other call.
      if (xhr.status === 401) notifyUnauthorized();
      const body = xhr.response as { error?: string; code?: string } | null;
      reject(new ApiError(xhr.status, body?.code ?? `http_${xhr.status}`, body?.error ?? xhr.statusText));
    };
    xhr.onerror = () => reject(new ApiError(0, "network", "upload failed"));
    xhr.onabort = () => reject(new ApiError(0, "aborted", "upload cancelled"));
    signal?.addEventListener("abort", () => xhr.abort(), { once: true });
    xhr.send(file);
  });
}
