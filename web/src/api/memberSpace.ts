// Per-home logical sizes measured by the server.
import { request } from "./client";
import type { MemberSpaceDto } from "./generated/MemberSpaceDto";

const path = "/v1/app-access/usage";

/** The current member's route takes no other account identifier. */
export const memberSpace = {
  mine: () => request<MemberSpaceDto[]>("GET", path + "/mine"),
  list: () => request<MemberSpaceDto[]>("GET", path),
  set: (user: number, limitMib: number | null) => request<void>("PUT", path + "/" + user, { limitMib }),
};
