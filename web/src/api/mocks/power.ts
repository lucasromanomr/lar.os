// Mock of `/api/v1/power`: a Raspberry Pi 5 reading its PMIC, about 6 W.
import type { EnergyDto } from "../generated/EnergyDto";
import type { EnergySettingsDto } from "../generated/EnergySettingsDto";
import type { NewWolDeviceDto } from "../generated/NewWolDeviceDto";
import type { ScheduleDto } from "../generated/ScheduleDto";
import type { ScheduleInputDto } from "../generated/ScheduleInputDto";
import type { WolDevice } from "../power";
import { json, type MockRoute, noContent } from "./respond";

const HOUR = 3_600_000;
const SHAPE = { day: { count: 24, step: HOUR, kwh: 0.0062 }, week: { count: 7, step: 24 * HOUR, kwh: 0.15 }, month: { count: 30, step: 24 * HOUR, kwh: 0.15 }, year: { count: 12, step: 30 * 24 * HOUR, kwh: 4.5 } } as const;

let settings: EnergySettingsDto = { tariffPerKwh: 0.8, currency: "BRL", estimateIdleWatts: 4, estimateMaxWatts: 12 };
let schedule: ScheduleDto = { enabled: true, action: "restart", repeat: "weekly", weekday: "sunday", time: "04:00", nextRun: new Date(Date.now() + 3 * 24 * HOUR).toISOString(), utcOffset: -10_800 };
let devices: WolDevice[] = [{ id: 1, name: "Desktop", mac: "3C:7C:3F:1A:22:9B", createdAt: new Date(Date.now() - 40 * 24 * HOUR).toISOString() }];
let nextId = 2;

function energy(range: EnergyDto["range"]): EnergyDto {
  const shape = SHAPE[range];
  const now = Date.now();
  const points = Array.from({ length: shape.count }, (_, i) => {
    const wiggle = 0.75 + 0.25 * Math.sin(i * 1.7) + 0.1 * Math.cos(i * 0.6);
    const kwh = Math.round(shape.kwh * wiggle * (i === shape.count - 1 ? 0.45 : 1) * 10_000) / 10_000;
    return { start: new Date(now - (shape.count - 1 - i) * shape.step).toISOString(), kwh };
  });
  const totalKwh = points.reduce((sum, p) => sum + p.kwh, 0);
  return {
    range, points, totalKwh, cost: Math.round(totalKwh * settings.tariffPerKwh * 100) / 100, currency: settings.currency,
    tariffPerKwh: settings.tariffPerKwh, source: "piPmic", includesPeripherals: false, utcOffset: -10_800,
  };
}

function saveSchedule(input: ScheduleInputDto): ScheduleDto {
  schedule = {
    ...input, weekday: input.repeat === "weekly" ? (input.weekday ?? "sunday") : null,
    nextRun: input.enabled ? new Date(Date.now() + 26 * HOUR).toISOString() : null, utcOffset: -10_800,
  };
  return schedule;
}

function wol(method: string, path: string, body: unknown): Response | undefined {
  if (path === "/wol/devices" && method === "POST") {
    const input = body as NewWolDeviceDto;
    const device = { id: nextId++, name: input.name.trim(), mac: input.mac.toUpperCase().replaceAll("-", ":"), createdAt: new Date().toISOString() };
    devices = [...devices, device];
    return json(201, device);
  }
  if (path === "/wol/devices") return json(200, devices);
  const match = /^\/wol\/devices\/(\d+)(\/wake)?$/.exec(path);
  if (!match) return undefined;
  if (method === "DELETE") devices = devices.filter((d) => d.id !== Number(match[1]));
  return noContent();
}

/** Answers the power routes. */
export const powerMock: MockRoute = (method, url, body) => {
  const path = url.pathname.replace(/^\/api\/v1\/power/, "");
  if (path === url.pathname) return undefined;
  if (path === "/now") return json(200, { watts: 6.2 + Math.sin(Date.now() / 5000) * 0.6, source: "piPmic", includesPeripherals: false, measuredAt: new Date().toISOString() });
  if (path === "/energy") return json(200, energy((url.searchParams.get("range") ?? "day") as EnergyDto["range"]));
  if (path === "/energy/settings") {
    if (method === "PUT") settings = body as EnergySettingsDto;
    return json(200, settings);
  }
  if (path === "/schedule") return json(200, method === "PUT" ? saveSchedule(body as ScheduleInputDto) : schedule);
  if (path === "/restart" || path === "/shutdown") return new Response(null, { status: 202 });
  return wol(method, path, body);
};
