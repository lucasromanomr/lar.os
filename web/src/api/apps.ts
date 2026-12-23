// Calls of the Store (`/api/v1/store`) and Apps (`/api/v1/apps`) features.
import type { AppsOverviewDto } from "./generated/AppsOverviewDto";
import type { AppUsageDto } from "./generated/AppUsageDto";
import type { AppUsageEntryDto } from "./generated/AppUsageEntryDto";
import type { FrameDto } from "./generated/FrameDto";
import type { FramingDto } from "./generated/FramingDto";
import type { LogLineDto } from "./generated/LogLineDto";
import type { RefreshDto } from "./generated/RefreshDto";
import type { StoreAppDto } from "./generated/StoreAppDto";
import type { StoreAppSummaryDto } from "./generated/StoreAppSummaryDto";
import type { StoreCategoryDto } from "./generated/StoreCategoryDto";
import type { StoreHomeDto } from "./generated/StoreHomeDto";
import type { StoreSourceDto } from "./generated/StoreSourceDto";
import { request } from "./client";
import { locale } from "@/i18n";

export type { AppDto } from "./generated/AppDto";
export type { AppStatusDto as AppStatus } from "./generated/AppStatusDto";
export type { PresenceDto } from "./generated/PresenceDto";
export type { ContainerDto } from "./generated/ContainerDto";
export type { AppsOverviewDto, AppUsageDto, AppUsageEntryDto, LogLineDto, StoreAppDto, StoreAppSummaryDto, StoreCategoryDto, StoreHomeDto, StoreSourceDto };

export type AppAction = "start" | "stop" | "restart";

const lang = () => `lang=${encodeURIComponent(locale)}`;

/**
 * Store listing filters, all optional. `arch: "all"` also lists apps made for other processors;
 * `sort: "updated"` puts the most recently changed first; `access: "none"` leaves out apps that
 * ask for system access.
 */
export type StoreQuery = { category?: string; q?: string; arch?: "all"; sort?: "updated"; source?: string; access?: "none" };

export function storeAppsPath({ category, q, arch, sort, source, access }: StoreQuery): string {
  const params = new URLSearchParams();
  if (category) params.set("category", category);
  if (q) params.set("q", q);
  if (arch) params.set("arch", arch);
  if (sort) params.set("sort", sort);
  if (source) params.set("source", source);
  if (access) params.set("access", access);
  params.set("lang", locale);
  return `/v1/store/apps?${params.toString()}`;
}

export const storeApi = {
  home: () => request<StoreHomeDto>("GET", `/v1/store?${lang()}`),
  categories: () => request<StoreCategoryDto[]>("GET", "/v1/store/categories"),
  apps: (query: StoreQuery) => request<StoreAppSummaryDto[]>("GET", storeAppsPath(query)),
  app: (id: string) => request<StoreAppDto>("GET", `/v1/store/apps/${encodeURIComponent(id)}?${lang()}`),
  refresh: () => request<RefreshDto>("POST", "/v1/store/refresh"),
  sources: () => request<StoreSourceDto[]>("GET", "/v1/store/sources"),
  /** Downloads and reads the store before keeping it, so it can take a while. */
  addSource: (name: string, url: string) => request<StoreSourceDto>("POST", "/v1/store/sources", { name, url }),
  setSourceEnabled: (id: string, enabled: boolean) => request<void>("PATCH", `/v1/store/sources/${encodeURIComponent(id)}`, { enabled }),
  removeSource: (id: string) => request<void>("DELETE", `/v1/store/sources/${encodeURIComponent(id)}`),
};

export const appsApi = {
  /** Loads the display address for a selected app without changing local open URLs. */
  address: async (id: string) => {
    const query = new URLSearchParams({ id, address: "true" });
    const result = await request<AppsOverviewDto>("GET", `/v1/apps?${query}`);
    return result.apps.find((app) => app.id === id)?.displayAddress ?? null;
  },
  overview: (signal?: AbortSignal) => request<AppsOverviewDto>("GET", "/v1/apps", undefined, signal),
  act: (id: string, action: AppAction) => request<void>("POST", `/v1/apps/${encodeURIComponent(id)}/${action}`),
  stats: (id: string) => request<AppUsageDto>("GET", `/v1/apps/${encodeURIComponent(id)}/stats`),
  /** Whether the app's page lets LarOS show it inside a window. */
  framing: (id: string) => request<FramingDto>("GET", `/v1/apps/${encodeURIComponent(id)}/framing`),
  /** Port on this server that shows the app's page with LarOS allowed to frame it; `null` = use the app's own address. */
  frame: (id: string, secure: boolean) =>
    request<FrameDto>("POST", `/v1/apps/${encodeURIComponent(id)}/frame`, { secure }),
  /** CPU, memory and network byte counters of every installed app (about a second). */
  usage: () => request<AppUsageEntryDto[]>("GET", "/v1/apps/usage"),
  logs: (id: string, tail: number) => request<LogLineDto[]>("GET", `/v1/apps/${encodeURIComponent(id)}/logs?tail=${tail}`),
};

/** Address of `GET /api/v1/apps/{id}/logs/download`: a text file of the last lines, of one service or all. */
export function logsDownloadUrl(id: string, service: string | null): string {
  const query = service ? `?service=${encodeURIComponent(service)}` : "";
  return `/api/v1/apps/${encodeURIComponent(id)}/logs/download${query}`;
}

/** Whether live log streaming works here (not in mock mode, which has no server). */
export const canFollowLogs = import.meta.env.VITE_MOCK !== "1" && typeof EventSource !== "undefined";

/**
 * The last `tail` lines, then live ones, over SSE (`log` events). Returns a function that
 * closes the stream.
 */
export function followLogs(id: string, tail: number, onLine: (line: LogLineDto) => void, onError: () => void): () => void {
  const source = new EventSource(`/api/v1/apps/${encodeURIComponent(id)}/logs?follow=true&tail=${tail}`);
  source.addEventListener("log", (event) => onLine(JSON.parse((event as MessageEvent<string>).data) as LogLineDto));
  source.addEventListener("error", () => {
    source.close();
    onError();
  });
  return () => source.close();
}
