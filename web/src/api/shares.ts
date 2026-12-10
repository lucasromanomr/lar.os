// Network shares (SMB) and the Time Machine destination (`/api/v1/shares`).

import { request } from "./client";
import type { CreateShareRequest } from "./generated/CreateShareRequest";
import type { SambaSetupDto } from "./generated/SambaSetupDto";
import type { SetTimeMachineRequest } from "./generated/SetTimeMachineRequest";
import type { ShareDto } from "./generated/ShareDto";
import type { SharesOverviewDto } from "./generated/SharesOverviewDto";
import type { TimeMachineDto } from "./generated/TimeMachineDto";
import type { UpdateShareRequest } from "./generated/UpdateShareRequest";

export const sharesApi = {
  overview: () => request<SharesOverviewDto>("GET", "/v1/shares"),
  create: (body: CreateShareRequest) => request<ShareDto>("POST", "/v1/shares", body),
  update: (id: number, body: UpdateShareRequest) => request<ShareDto>("PATCH", `/v1/shares/${id}`, body),
  remove: (id: number) => request<void>("DELETE", `/v1/shares/${id}`),
  setPassword: (username: string, password: string) =>
    request<void>("PUT", `/v1/shares/users/${encodeURIComponent(username)}/password`, { password }),
  timeMachine: () => request<TimeMachineDto>("GET", "/v1/shares/time-machine"),
  setTimeMachine: (body: SetTimeMachineRequest) => request<TimeMachineDto>("PUT", "/v1/shares/time-machine", body),
  /** Adds LarOS's include line to smb.conf and reloads Samba. */
  setUpSamba: () => request<SambaSetupDto>("POST", "/v1/shares/setup"),
};
