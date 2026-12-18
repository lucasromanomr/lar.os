// Mock of `/api/v1/wireguard`: the server set up and on, two devices (one connected now), and the
// wg-easy app taken over from the existing installation on 51820/udp, so screenshots show every part of the group.
import type { WireguardClientDto } from "../generated/WireguardClientDto";
import type { WireguardSettingsRequest } from "../generated/WireguardSettingsRequest";
import type { WireguardStatusDto } from "../generated/WireguardStatusDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

let clients: WireguardClientDto[] = [
  { id: 1, name: "iPhone do Lucas", address: "10.14.0.2", enabled: true, createdAt: ago(9000), latestHandshake: ago(1), endpoint: "203.0.113.7:51234", rxBytes: 48_300_000, txBytes: 312_000_000 },
  { id: 2, name: "MacBook", address: "10.14.0.3", enabled: true, createdAt: ago(8000), latestHandshake: ago(190), endpoint: null, rxBytes: 1_200_000, txBytes: 9_800_000 },
];
let status: WireguardStatusDto = {
  toolsInstalled: true, running: true, suggestedPort: 51822, suggestedSubnet: "10.14.0.0/24", lan: ["192.168.8.0/24"],
  server: { enabled: true, endpoint: "home.example.com", port: 51822, subnet: "10.14.0.0/24", address: "10.14.0.1", routeAll: false, dns: "1.1.1.1", publicKey: "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=" },
  clients: [],
  foreign: [{ name: "lar-wireguard", image: "ghcr.io/wg-easy/wg-easy:14", ports: [51820], running: true }],
};

const snapshot = (): WireguardStatusDto => ({ ...status, clients });

function configure(body: WireguardSettingsRequest): Response {
  if (body.port === 51820) return json(409, { error: "port in use", code: "wireguard_port_in_use", params: { port: "51820", suggestion: "51822" } });
  const address = body.subnet.replace(/0\/\d+$/, "1");
  status = { ...status, running: body.enabled, server: { ...body, address, publicKey: status.server?.publicKey ?? "" } };
  return json(200, snapshot());
}

function conf(client: WireguardClientDto): string {
  const s = status.server;
  return `[Interface]\nPrivateKey = mock${client.id}\nAddress = ${client.address}/32\nDNS = ${s?.dns ?? ""}\n\n[Peer]\nPublicKey = ${s?.publicKey ?? ""}\nAllowedIPs = 10.14.0.0/24, 192.168.8.0/24\nEndpoint = ${s?.endpoint ?? ""}:${s?.port ?? 0}\nPersistentKeepalive = 25\n`;
}

/** Answers WireGuard requests. */
export const wireguardMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (path === "/api/v1/wireguard") return method === "PUT" ? configure(body as WireguardSettingsRequest) : json(200, snapshot());
  if (path === "/api/v1/wireguard/install") return noContent();
  if (path === "/api/v1/wireguard/clients" && method === "POST") {
    const name = (body as { name: string }).name;
    if (clients.some((c) => c.name === name)) return failure(409, "wireguard_client_name_taken", "taken");
    const id = Math.max(0, ...clients.map((c) => c.id)) + 1;
    const client: WireguardClientDto = { id, name, address: `10.14.0.${id + 1}`, enabled: true, createdAt: new Date().toISOString(), latestHandshake: null, endpoint: null, rxBytes: 0, txBytes: 0 };
    clients = [...clients, client];
    return json(201, client);
  }
  const match = /^\/api\/v1\/wireguard\/clients\/(\d+)(\/config)?$/.exec(path);
  const client = match ? clients.find((c) => c.id === Number(match[1])) : undefined;
  if (!match) return undefined;
  if (!client) return failure(404, "not_found", "device not found");
  if (match[2]) return json(200, { fileName: `${client.name.replace(/[^A-Za-z0-9_=+.-]/g, "-").slice(0, 15)}.conf`, text: conf(client) });
  if (method === "PATCH") clients = clients.map((c) => (c.id === client.id ? { ...c, enabled: (body as { enabled: boolean }).enabled } : c));
  if (method === "DELETE") clients = clients.filter((c) => c.id !== client.id);
  return noContent();
};
