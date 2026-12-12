import { request } from "./client";
import type { AppDependenciesDto } from "./generated/AppDependenciesDto";
import type { AppDependencyDto } from "./generated/AppDependencyDto";

export type { AppDependencyDto };
const path = (id: string) => `/v1/apps/${encodeURIComponent(id)}/dependencies`;

export const dependencyApi = {
  get: (id: string, signal?: AbortSignal) => request<AppDependenciesDto>("GET", path(id), undefined, signal),
  save: (id: string, links: AppDependencyDto[]) => request<void>("PUT", path(id), links),
};
