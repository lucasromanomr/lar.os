// Administrative recovery points. The repository password stays on the server.
import { request } from "./client";
import type { AppProtectionDto } from "./generated/AppProtectionDto";
import type { AppProtectionRequest } from "./generated/AppProtectionRequest";
import type { AppRecoveryRequest } from "./generated/AppRecoveryRequest";
import type { JobTicketDto } from "./generated/JobTicketDto";

const path = (id: string) => `/v1/apps/${encodeURIComponent(id)}/protection`;

/** Read coverage, opt in or explicitly confirm a full recovery. */
export const protectionApi = {
  get: (id: string) => request<AppProtectionDto>("GET", path(id)),
  save: (id: string, body: AppProtectionRequest) => request<void>("PUT", path(id), body),
  recover: (id: string, body: AppRecoveryRequest) => request<JobTicketDto>("POST", `${path(id)}/recover`, body),
};
