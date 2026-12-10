// Share links: public links to one file or folder (docs/features/share-links.md).
import { request } from "./client";
import type { CreatedShareLinkDto } from "./generated/CreatedShareLinkDto";
import type { CreateShareLinkDto } from "./generated/CreateShareLinkDto";
import type { ListingDto } from "./generated/ListingDto";
import type { ShareLinkDto } from "./generated/ShareLinkDto";
import type { SharedItemDto } from "./generated/SharedItemDto";

export type { CreateShareLinkDto as NewShareLink } from "./generated/CreateShareLinkDto";
export type { CreatedShareLinkDto as CreatedShareLink } from "./generated/CreatedShareLinkDto";
export type { ShareLinkDto as ShareLink } from "./generated/ShareLinkDto";
export type { SharedItemDto as SharedItem } from "./generated/SharedItemDto";

const q = encodeURIComponent;

/** The owner's side (session required). */
export const shareLinksApi = {
  list: () => request<ShareLinkDto[]>("GET", "/v1/share-links"),
  create: (body: CreateShareLinkDto) => request<CreatedShareLinkDto>("POST", "/v1/share-links", body),
  revoke: (id: number) => request<void>("DELETE", `/v1/share-links/${id}`),
};

/** The visitor's side (no session): everything is keyed by the token in the URL. */
export const publicShareApi = {
  item: (token: string) => request<SharedItemDto>("GET", `/public/share/${q(token)}`),
  unlock: (token: string, password: string) => request<void>("POST", `/public/share/${q(token)}/unlock`, { password }),
  list: (token: string, path: string) => request<ListingDto>("GET", `/public/share/${q(token)}/list?path=${q(path)}`),
};

/** Download URL inside a share; `path` is relative to the shared folder, empty for a file link. */
export function publicDownloadUrl(token: string, path = ""): string {
  return `/api/public/share/${q(token)}/download${path ? `?path=${q(path)}` : ""}`;
}
