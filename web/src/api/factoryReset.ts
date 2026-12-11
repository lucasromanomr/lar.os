// Factory reset (`/api/v1/factory-reset`).
import { api, request } from "./client";
import type { FactoryResetDto } from "./generated/FactoryResetDto";
import type { FactoryResetInputDto } from "./generated/FactoryResetInputDto";

/** Typed calls of the factory reset feature. */
export const factoryResetApi = {
  /** Checks the password and starts the reset; the server restarts a moment later. */
  start: (password: string) =>
    request<FactoryResetDto>("POST", "/v1/factory-reset", { password } satisfies FactoryResetInputDto),
  /** Whether the server answers right now, for waiting through its restart. */
  reachable: () => api.authStatus().then(() => true, () => false),
};
