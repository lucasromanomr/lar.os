// The server's own DNS servers (`/api/v1/network/dns`).
import { request } from "./client";
import type { DnsDto } from "./generated/DnsDto";
import type { DnsInputDto } from "./generated/DnsInputDto";

/** Typed calls of the DNS group. */
export const dnsApi = {
  get: () => request<DnsDto>("GET", "/v1/network/dns"),
  /** Every server is asked a question first; a silent one answers 409 and nothing changes. */
  set: (input: DnsInputDto) => request<DnsDto>("PUT", "/v1/network/dns", input),
};
