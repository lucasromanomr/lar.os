// Usage history of the server (`/api/v1/system/history`).
import { request } from "./client";
import type { HistoryDto } from "./generated/HistoryDto";

/** The windows the server keeps history for. */
export type HistoryRange = "hour" | "day" | "week";

/** Averaged usage of the last hour (1-minute buckets), day (5 minutes) or week (1 hour). */
export const historyApi = {
  get: (range: HistoryRange) => request<HistoryDto>("GET", `/v1/system/history?range=${range}`),
};
