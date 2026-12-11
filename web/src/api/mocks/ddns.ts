// Mock of `/api/v1/ddns`: a DuckDNS name kept up to date an hour ago.
import type { DdnsDto } from "../generated/DdnsDto";
import type { SaveDdnsDto } from "../generated/SaveDdnsDto";
import { json, type MockRoute, noContent } from "./respond";

const hourAgo = () => new Date(Date.now() - 3_600_000).toISOString();

let ddns: DdnsDto | null = {
  provider: "duckdns", hostname: "casa-lucas", fullName: "casa-lucas.duckdns.org", enabled: true,
  status: { ip: "203.0.113.7", updatedAt: hourAgo(), checkedAt: new Date().toISOString(), error: null },
};

/** Answers dynamic DNS requests. */
export const ddnsMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/ddns/update" && method === "POST") {
    if (!ddns) return undefined;
    const now = new Date().toISOString();
    ddns = { ...ddns, status: { ...ddns.status, updatedAt: now, checkedAt: now, error: null } };
    return json(200, ddns);
  }
  if (url.pathname !== "/api/v1/ddns") return undefined;
  if (method === "GET") return json(200, ddns);
  if (method === "DELETE") {
    ddns = null;
    return noContent();
  }
  if (method !== "PUT") return undefined;
  const wanted = body as SaveDdnsDto;
  const hostname = wanted.hostname.replace(/\.duckdns\.org$/, "");
  const fullName = wanted.provider === "duckdns" ? `${hostname}.duckdns.org` : hostname;
  const now = new Date().toISOString();
  ddns = { provider: wanted.provider, hostname, fullName, enabled: wanted.enabled,
    status: { ip: "203.0.113.7", updatedAt: now, checkedAt: now, error: null } };
  return json(200, ddns);
};
