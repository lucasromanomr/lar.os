// Cloud drives: Google Drive mounted under Volumes/ through rclone (docs/features/cloud-drives.md).
import { request } from "./client";
import type { AuthorizeCloudDriveRequest } from "./generated/AuthorizeCloudDriveRequest";
import type { CloudDriveDto } from "./generated/CloudDriveDto";
import type { CloudDriveListDto } from "./generated/CloudDriveListDto";
import type { CreateCloudDriveRequest } from "./generated/CreateCloudDriveRequest";
import type { CreatedCloudDriveDto } from "./generated/CreatedCloudDriveDto";
import type { SignInDto } from "./generated/SignInDto";

export type { CloudDriveDto as CloudDrive } from "./generated/CloudDriveDto";
export type { CloudDriveListDto as CloudDriveList } from "./generated/CloudDriveListDto";
export type { CloudDriveStateDto as CloudDriveState } from "./generated/CloudDriveStateDto";
export type { SignInDto as SignIn } from "./generated/SignInDto";
export type { AuthorizeCloudDriveRequest as AuthorizeCloudDrive } from "./generated/AuthorizeCloudDriveRequest";

const base = "/v1/cloud-drives";
const force = (on: boolean) => (on ? "?force=true" : "");

export const cloudDrivesApi = {
  list: () => request<CloudDriveListDto>("GET", base),
  create: (body: CreateCloudDriveRequest) => request<CreatedCloudDriveDto>("POST", base, body),
  /** Starts the sign-in again; `client` replaces the stored OAuth client. */
  connect: (id: number, client?: { clientId: string; clientSecret: string }) => request<SignInDto>("POST", `${base}/${id}/connect`, client),
  authorize: (id: number, body: AuthorizeCloudDriveRequest) => request<CloudDriveDto>("POST", `${base}/${id}/authorize`, body),
  mount: (id: number) => request<CloudDriveDto>("POST", `${base}/${id}/mount`),
  unmount: (id: number, forced = false) => request<CloudDriveDto>("POST", `${base}/${id}/unmount${force(forced)}`),
  remove: (id: number, forced = false) => request<void>("DELETE", `${base}/${id}${force(forced)}`),
};
