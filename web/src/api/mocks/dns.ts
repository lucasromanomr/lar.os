// Mock of `/api/v1/network/dns`: the router's server in use; 192.168.8.9 never answers.
import type { DnsDto } from "../generated/DnsDto";
import type { DnsInputDto } from "../generated/DnsInputDto";
import { json, type MockRoute } from "./respond";

const PRESETS = { cloudflare: ["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111"], google: ["8.8.8.8", "8.8.4.4", "2001:4860:4860::8888"] };
let dns: DnsDto = { provider: "router", servers: [], inUse: ["192.168.8.1"] };

/** Answers DNS requests. */
export const dnsMock: MockRoute = (method, url, body) => {
  if (url.pathname !== "/api/v1/network/dns") return undefined;
  if (method === "GET") return json(200, dns);
  if (method !== "PUT") return undefined;
  const input = body as DnsInputDto;
  const servers = input.provider === "custom" ? input.servers : input.provider === "router" ? [] : PRESETS[input.provider];
  if (input.provider === "custom" && servers.length === 0) return json(400, { error: "give 1 to 3 DNS servers", code: "dns_server_count", params: { max: "3" } });
  if (servers.includes("192.168.8.9")) {
    return json(409, { error: "192.168.8.9 does not answer", code: "dns_server_not_answering", params: { server: "192.168.8.9" } });
  }
  dns = { provider: input.provider, servers, inUse: servers.length ? servers : ["192.168.8.1"] };
  return json(200, dns);
};
