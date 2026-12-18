// LarOS's own updates (`/api/v1/updates`): status, check now and install.
import { request } from "./client";
import type { UpdateProgressDto } from "./generated/UpdateProgressDto";
import type { UpdateStatusDto } from "./generated/UpdateStatusDto";

const BASE = "/v1/updates";

/** Typed calls of the updates feature. */
export const updatesApi = {
  /** What runs, what is newest on the channel and what the updater is doing. */
  status: (signal?: AbortSignal) => request<UpdateStatusDto>("GET", BASE, undefined, signal),
  /** The last attempt and its log, even after the server restarts. */
  progress: (signal?: AbortSignal) => request<UpdateProgressDto | null>("GET", `${BASE}/progress`, undefined, signal),
  /** Asks GitHub now; reports network and rate-limit failures by code. */
  check: () => request<UpdateStatusDto>("POST", `${BASE}/check`),
  /** Install the offered interface, or restore the bundled UI with revision zero. */
  switchWeb: (revision: number) => request<number>("POST", `${BASE}/web/${revision}`),
  /** Starts download, checks and install in the background (202). */
  install: () => request<UpdateStatusDto>("POST", `${BASE}/install`),
};
