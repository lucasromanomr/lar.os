// Folders shared with members (`docs/features/shared-folders.md`).
import { request } from "./client";
import type { SharedFolderDto } from "./generated/SharedFolderDto";
import type { SharedFolderRequest } from "./generated/SharedFolderRequest";

export type { SharedFolderDto as SharedFolder };

/** Typed calls of the shared folders feature. */
export const sharedFoldersApi = {
  /** The signed-in member's shared folders (empty for administrators). */
  mine: () => request<SharedFolderDto[]>("GET", "/v1/account/shared-folders"),
  /** Administrators: the folders shared with one account. */
  forUser: (userId: number) => request<SharedFolderDto[]>("GET", `/v1/shared-folders/users/${userId}`),
  /** Administrators: replaces them and answers with the stored list. */
  setForUser: (userId: number, folders: SharedFolderRequest[]) =>
    request<SharedFolderDto[]>("PUT", `/v1/shared-folders/users/${userId}`, { folders }),
};
