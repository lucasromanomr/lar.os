// SSH server switch and its tailnet-only option (`/api/v1/ssh`).
import { request } from "./client";
import type { SshAccessDto } from "./generated/SshAccessDto";
import type { SshSettingsDto } from "./generated/SshSettingsDto";

/** Typed calls of the SSH feature. */
export const sshApi = {
  get: () => request<SshAccessDto>("GET", "/v1/ssh"),
  /** Sends the whole wanted state; answers the new one. */
  set: (settings: SshSettingsDto) => request<SshAccessDto>("PUT", "/v1/ssh", settings),
};
