// Mock of `/api/v1/automations`: a nightly restart and a hot-CPU alert.
import type { AutomationDto } from "../generated/AutomationDto";
import type { NewAutomationDto } from "../generated/NewAutomationDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString().replace(/\.\d+Z$/, "Z");

let items: AutomationDto[] = [
  { id: 1, name: "Reiniciar o Immich", trigger: { kind: "daily", minute: 240, days: 127 }, action: { kind: "restart", app: "immich" }, enabled: true, last: { at: ago(300), error: null } },
  { id: 2, name: "CPU quente", trigger: { kind: "above", metric: "cpu", limit: 90, minutes: 10 }, action: { kind: "notify" }, enabled: true, last: null },
];

const BASE = "/api/v1/automations";

function add(body: NewAutomationDto): Response {
  if (!body.name.trim()) return failure(400, "automation_name_invalid", "a name has 1 to 64 characters");
  const made: AutomationDto = { id: Math.max(0, ...items.map((a) => a.id)) + 1, ...body, enabled: true, last: null };
  items = [...items, made];
  return json(201, made);
}

/** Answers the automation routes in memory. */
export const automationsMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (!path.startsWith(BASE)) return undefined;
  if (path === BASE) return method === "POST" ? add(body as NewAutomationDto) : json(200, items);
  const [id, verb] = path.slice(BASE.length + 1).split("/");
  const found = items.find((a) => a.id === Number(id));
  if (!found) return failure(404, "not_found", "no such automation");
  if (verb === "run") {
    const last = { at: ago(0), error: null };
    items = items.map((a) => (a === found ? { ...a, last } : a));
    return json(200, last);
  }
  if (method === "DELETE") {
    items = items.filter((a) => a !== found);
    return noContent();
  }
  const saved = { ...found, ...(body as Partial<AutomationDto>) };
  items = items.map((a) => (a === found ? saved : a));
  return json(200, saved);
};
