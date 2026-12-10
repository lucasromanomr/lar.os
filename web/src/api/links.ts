// Links API: thin wrappers over `/api/v1/links` (see docs/features/links.md).
import { request } from "./client";
import type { LinkDto } from "./generated/LinkDto";
import type { LinkInputDto } from "./generated/LinkInputDto";

export type { LinkDto as Link } from "./generated/LinkDto";
export type { LinkInputDto as LinkInput } from "./generated/LinkInputDto";

export const linksApi = {
  list: () => request<LinkDto[]>("GET", "/v1/links"),
  add: (input: LinkInputDto) => request<LinkDto>("POST", "/v1/links", input),
  update: (id: number, input: LinkInputDto) => request<LinkDto>("PUT", `/v1/links/${id}`, input),
  remove: (id: number) => request<void>("DELETE", `/v1/links/${id}`),
};
