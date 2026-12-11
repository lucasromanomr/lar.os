// Which installed apps each member may use, for administrators (`/api/v1/app-access`).
import { request } from "./client";
import type { AppAccessDto } from "./generated/AppAccessDto";

/** Typed calls of the app access feature. */
export const appAccessApi = {
  get: (userId: number) => request<AppAccessDto>("GET", `/v1/app-access/users/${userId}`),
  /** Replaces the member's apps; answers with what the server kept. */
  set: (userId: number, apps: string[]) => request<AppAccessDto>("PUT", `/v1/app-access/users/${userId}`, { apps }),
};
