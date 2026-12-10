// SMB and NFS shares mounted under Volumes (`/api/v1/remote-mounts`).
import { request } from "./client";
import type { CreateRemoteMountRequest } from "./generated/CreateRemoteMountRequest";
import type { DiscoveredSharesDto } from "./generated/DiscoveredSharesDto";
import type { DiscoverSharesRequest } from "./generated/DiscoverSharesRequest";
import type { RemoteMountDto } from "./generated/RemoteMountDto";
import type { RemoteMountListDto } from "./generated/RemoteMountListDto";
import type { UpdateRemoteMountRequest } from "./generated/UpdateRemoteMountRequest";

const BASE = "/v1/remote-mounts";

/** Typed calls of the remote mounts feature. */
export const remoteMountsApi = {
  list: () => request<RemoteMountListDto>("GET", BASE),
  /** Saves and mounts right away; a failed mount still saves (see the entry's `state`). */
  create: (body: CreateRemoteMountRequest) => request<RemoteMountDto>("POST", BASE, body),
  update: (id: number, body: UpdateRemoteMountRequest) => request<RemoteMountDto>("PATCH", `${BASE}/${id}`, body),
  remove: (id: number) => request<void>("DELETE", `${BASE}/${id}`),
  mount: (id: number) => request<RemoteMountDto>("POST", `${BASE}/${id}/mount`),
  unmount: (id: number) => request<RemoteMountDto>("POST", `${BASE}/${id}/unmount`),
  discover: (body: DiscoverSharesRequest) => request<DiscoveredSharesDto>("POST", `${BASE}/discover`, body),
};
