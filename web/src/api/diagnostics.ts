// Settings > Advanced > Diagnostics: restarting the LarOS service.
import { request } from "./client";

/** Typed calls of the diagnostics group. */
export const diagnosticsApi = {
  /** Answers 202; the LarOS service restarts a second later. Apps keep running. */
  restart: () => request<void>("POST", "/v1/system/restart"),
};
