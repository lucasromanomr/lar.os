// Activity timeline (`/api/v1/activity`).
import { request } from "./client";
import type { ActivityPageDto } from "./generated/ActivityPageDto";

/** Newest changes first; pass the previous page's `next` as `before` for older ones. */
export const activityApi = {
  page: (before?: number) => request<ActivityPageDto>("GET", `/v1/activity?limit=50${before === undefined ? "" : `&before=${before}`}`),
};
