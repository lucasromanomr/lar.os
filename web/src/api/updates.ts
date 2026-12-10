// LarOS's own updates (`/api/v1/updates`): status, check now and install.
import { request } from "./client";
import type { UpdateStatusDto } from "./generated/UpdateStatusDto";

const BASE = "/v1/updates";

/** Typed calls of the updates feature. */
export const updatesApi = {
  /** What runs, what is newest on the channel and what the updater is doing. */
  status: () => request<UpdateStatusDto>("GET", BASE),
  /** Asks GitHub now; fails with `update_check_failed` when it cannot. */
  check: () => request<UpdateStatusDto>("POST", `${BASE}/check`),
  /** Starts download, checks and install in the background (202). */
  install: () => request<UpdateStatusDto>("POST", `${BASE}/install`),
};
