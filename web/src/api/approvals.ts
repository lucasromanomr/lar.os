// Requests from one's API tokens that wait for an answer (`/api/v1/account/approvals`).
import { request } from "./client";
import type { ApprovalDto } from "./generated/ApprovalDto";

const BASE = "/v1/account/approvals";

/** Typed calls of the approvals feature. */
export const approvalsApi = {
  /** The latest requests, newest first. */
  list: () => request<ApprovalDto[]>("GET", BASE),
  /** The token may repeat that one request, once, within ten minutes. */
  approve: (id: number) => request<ApprovalDto>("POST", `${BASE}/${id}/approve`),
  deny: (id: number) => request<ApprovalDto>("POST", `${BASE}/${id}/deny`),
};
