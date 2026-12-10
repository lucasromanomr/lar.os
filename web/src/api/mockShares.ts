// Fake `/api/v1/shares` for `VITE_MOCK=1`. `?samba=missing` or `?samba=include` show the other
// Samba states; by default Samba is installed and running.

import type { ShareDto } from "./generated/ShareDto";
import type { SambaStatusDto } from "./generated/SambaStatusDto";
import type { TimeMachineDto } from "./generated/TimeMachineDto";
import { apiError, empty, json } from "./mockResponse";

let nextId = 3;
let shares: ShareDto[] = [
  { id: 1, name: "Media", path: "Media", readOnly: false, guestAccess: false, users: ["lucas"] },
  { id: 2, name: "Fotos", path: "Photos", readOnly: true, guestAccess: true, users: ["lucas"] },
];
let timeMachine: TimeMachineDto = { enabled: true, name: "Time Machine", path: "TimeMachine", quotaGb: 500, users: ["lucas"] };

function sambaStatus(): SambaStatusDto {
  const mode = new URLSearchParams(globalThis.location?.search ?? "").get("samba");
  return {
    installed: mode !== "missing",
    running: mode !== "missing",
    needsInclude: mode === "include",
    configPath: "/etc/samba/lar.conf",
  };
}

function nameTaken(name: string, exceptId: number | null): boolean {
  const lower = name.trim().toLowerCase();
  return shares.some((s) => s.id !== exceptId && s.name.toLowerCase() === lower) || timeMachine.name.toLowerCase() === lower;
}

function upsert(id: number | null, body: Partial<ShareDto>): Response {
  if (body.name !== undefined && nameTaken(body.name, id)) return apiError(409, "conflict", "name taken");
  if (body.path === "missing") return apiError(400, "invalid", "folder does not exist");
  if (id === null) {
    const share: ShareDto = { id: nextId++, name: "", path: "", readOnly: false, guestAccess: false, users: [], ...body };
    shares = [...shares, share];
    return json(201, share);
  }
  const current = shares.find((s) => s.id === id);
  if (!current) return apiError(404, "not_found", "no such share");
  const updated = { ...current, ...body };
  shares = shares.map((s) => (s.id === id ? updated : s));
  return json(200, updated);
}

/** Answers a `/api/v1/shares...` request, or `null` for any other path. */
export function sharesMock(method: string, pathname: string, body: unknown): Response | null {
  if (pathname !== "/api/v1/shares" && !pathname.startsWith("/api/v1/shares/")) return null;
  const rest = pathname.slice("/api/v1/shares".length).replace(/^\//, "");
  if (rest === "" && method === "GET") return json(200, { shares, status: sambaStatus() });
  if (rest === "" && method === "POST") return upsert(null, body as Partial<ShareDto>);
  if (rest === "time-machine") {
    if (method === "PUT") timeMachine = { quotaGb: null, users: [], ...(body as Partial<TimeMachineDto>) } as TimeMachineDto;
    return json(200, timeMachine);
  }
  if (rest.startsWith("users/") && method === "PUT") {
    return sambaStatus().installed ? empty(204) : apiError(503, "unavailable", "Samba is not installed");
  }
  const id = Number(rest);
  if (method === "PATCH") return upsert(id, body as Partial<ShareDto>);
  if (method === "DELETE") {
    shares = shares.filter((s) => s.id !== id);
    return empty(204);
  }
  return apiError(404, "not_found", "not found");
}
