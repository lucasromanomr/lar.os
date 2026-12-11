// Dynamic DNS (`/api/v1/ddns`): one name kept pointing at this home's public address.

import { request } from "./client";
import type { DdnsDto } from "./generated/DdnsDto";
import type { SaveDdnsDto } from "./generated/SaveDdnsDto";

/** The setting, wrapped so "none saved" (`null`) is not mistaken for "still loading". */
export type DdnsSetting = { ddns: DdnsDto | null };

export const ddnsApi = {
  get: async (): Promise<DdnsSetting> => ({ ddns: await request<DdnsDto | null>("GET", "/v1/ddns") }),
  save: (body: SaveDdnsDto) => request<DdnsDto>("PUT", "/v1/ddns", body),
  remove: () => request<void>("DELETE", "/v1/ddns"),
  update: () => request<DdnsDto>("POST", "/v1/ddns/update"),
};
