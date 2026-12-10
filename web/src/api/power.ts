// Power actions, schedule, Wake-on-LAN and energy (`/api/v1/power`).
import { request } from "./client";
import type { EnergyDto } from "./generated/EnergyDto";
import type { EnergySettingsDto } from "./generated/EnergySettingsDto";
import type { NewWolDeviceDto } from "./generated/NewWolDeviceDto";
import type { PowerActionDto } from "./generated/PowerActionDto";
import type { PowerNowDto } from "./generated/PowerNowDto";
import type { ScheduleDto } from "./generated/ScheduleDto";
import type { ScheduleInputDto } from "./generated/ScheduleInputDto";
import type { WolDeviceDto } from "./generated/WolDeviceDto";

/** Range of the energy chart. */
export type EnergyRange = EnergyDto["range"];

/**
 * A saved Wake-on-LAN device. The generated type says `bigint` for the id (an `i64` without a
 * TypeScript override), but JSON always carries a plain number.
 */
export type WolDevice = Omit<WolDeviceDto, "id"> & { id: number };

const BASE = "/v1/power";

/** Typed calls of the power feature. */
export const powerApi = {
  /** Restart or shut down; the server answers 202 and acts about a second later. */
  act: (action: PowerActionDto) => request<void>("POST", `${BASE}/${action}`, { confirm: true }),
  now: () => request<PowerNowDto>("GET", `${BASE}/now`),
  energy: (range: EnergyRange) => request<EnergyDto>("GET", `${BASE}/energy?range=${range}`),
  energySettings: () => request<EnergySettingsDto>("GET", `${BASE}/energy/settings`),
  saveEnergySettings: (body: EnergySettingsDto) => request<EnergySettingsDto>("PUT", `${BASE}/energy/settings`, body),
  schedule: () => request<ScheduleDto>("GET", `${BASE}/schedule`),
  saveSchedule: (body: ScheduleInputDto) => request<ScheduleDto>("PUT", `${BASE}/schedule`, body),
  devices: () => request<WolDevice[]>("GET", `${BASE}/wol/devices`),
  addDevice: (body: NewWolDeviceDto) => request<WolDevice>("POST", `${BASE}/wol/devices`, body),
  removeDevice: (id: number) => request<void>("DELETE", `${BASE}/wol/devices/${id}`),
  wake: (id: number) => request<void>("POST", `${BASE}/wol/devices/${id}/wake`),
};
