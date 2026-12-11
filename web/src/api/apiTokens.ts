// Personal API tokens (`/api/v1/account/api-tokens`): for agents, scripts and integrations.
import { request } from "./client";
import type { ApiTokenDto } from "./generated/ApiTokenDto";
import type { ApiTokenOptionsDto } from "./generated/ApiTokenOptionsDto";
import type { CreateApiTokenDto } from "./generated/CreateApiTokenDto";
import type { CreatedApiTokenDto } from "./generated/CreatedApiTokenDto";

const BASE = "/v1/account/api-tokens";

/** Typed calls of the API tokens feature. */
export const apiTokensApi = {
  list: () => request<ApiTokenDto[]>("GET", BASE),
  /** Answers the token with its secret, which is shown this once. */
  create: (body: CreateApiTokenDto) => request<CreatedApiTokenDto>("POST", BASE, body),
  revoke: (id: number) => request<void>("DELETE", `${BASE}/${id}`),
  /** Turns simulation or "ask before every change" on or off. */
  setOptions: (id: number, body: ApiTokenOptionsDto) => request<ApiTokenDto>("PATCH", `${BASE}/${id}`, body),
};
