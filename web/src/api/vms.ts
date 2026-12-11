// Virtual machines run by libvirt (`/api/v1/vms`).
import { request } from "./client";
import type { CreateVmDto } from "./generated/CreateVmDto";
import type { VmPowerActionDto } from "./generated/VmPowerActionDto";
import type { VmsDto } from "./generated/VmsDto";

const path = (name: string) => `/v1/vms/${encodeURIComponent(name)}`;

/** Typed calls of the virtual machines feature. */
export const vmsApi = {
  /** The host's support and, when it is ready, its machines. */
  list: () => request<VmsDto>("GET", "/v1/vms"),
  /** Starts making a machine; it shows in `creating` until it boots. */
  create: (dto: CreateVmDto) => request<void>("POST", "/v1/vms", dto),
  /** Clears a failed creation from the list. */
  dismiss: (name: string) => request<void>("DELETE", `/v1/vms/creations/${encodeURIComponent(name)}`),
  power: (name: string, action: VmPowerActionDto) => request<void>("POST", `${path(name)}/power`, { action }),
  setAutostart: (name: string, on: boolean) => request<void>("PUT", `${path(name)}/autostart`, { on }),
  /** Deletes a stopped machine; `keepDisks` leaves its disk files in place. */
  remove: (name: string, keepDisks: boolean) => request<void>("DELETE", `${path(name)}${keepDisks ? "?keepDisks=true" : ""}`),
};
