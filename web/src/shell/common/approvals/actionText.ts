import type { MessageKey, Vars } from "@/i18n";

/** A translation key with its values. */
export type Text = { key: MessageKey; vars?: Vars };

/** The parts of a held request that say what it does. */
export type Action = { method: string; path: string; body: string | null };

type Rule = { method: string; pattern: RegExp; text: (m: RegExpExecArray, query: URLSearchParams, body: Record<string, unknown>) => Text | undefined };

function named(key: MessageKey, variable: string, value: unknown): Text | undefined {
  return typeof value === "string" && value.length > 0 ? { key, vars: { [variable]: value } } : undefined;
}

const RULES: readonly Rule[] = [
  { method: "PUT", pattern: /^\/api\/v1\/cloudflare\/app-addresses$/, text: (_m, _q, body) =>
    named(body.autoNewApps === false ? "approvals.action.activateAppAddressesManual" : "approvals.action.activateAppAddressesAuto", "host", body.hostname) },
  { method: "PUT", pattern: /^\/api\/v1\/cloudflare\/app-addresses\/new-apps$/, text: (_m, _q, body) =>
    typeof body.enabled === "boolean" ? { key: body.enabled ? "approvals.action.autoNewAppAddressesOn" : "approvals.action.autoNewAppAddressesOff" } : undefined },
  { method: "DELETE", pattern: /^\/api\/v1\/apps\/([^/]+)$/, text: (m, q) => ({
    key: q.get("deleteData") === "true" ? "approvals.action.uninstallWithData" : "approvals.action.uninstall", vars: { app: m[1] ?? "" } }) },
  { method: "DELETE", pattern: /^\/api\/v1\/files\/trash\/[^/]+$/, text: () => ({ key: "approvals.action.deleteForever" }) },
  { method: "DELETE", pattern: /^\/api\/v1\/vms\/([^/]+)$/, text: (m) => ({ key: "approvals.action.deleteVm", vars: { vm: m[1] ?? "" } }) },
  { method: "POST", pattern: /^\/api\/v1\/power\/restart$/, text: () => ({ key: "approvals.action.reboot" }) },
  { method: "POST", pattern: /^\/api\/v1\/power\/shutdown$/, text: () => ({ key: "approvals.action.shutdown" }) },
  { method: "POST", pattern: /^\/api\/v1\/system\/restart$/, text: () => ({ key: "approvals.action.restartLaros" }) },
  { method: "POST", pattern: /^\/api\/v1\/apps\/install$/, text: (_m, _q, b) => named("approvals.action.install", "app", b.storeId) },
  { method: "POST", pattern: /^\/api\/v1\/apps\/([^/]+)\/update$/, text: (m) => ({ key: "approvals.action.update", vars: { app: m[1] ?? "" } }) },
  { method: "POST", pattern: /^\/api\/v1\/apps\/([^/]+)\/(start|stop|restart)$/, text: (m) => ({
    key: `approvals.action.app.${m[2] as "start" | "stop" | "restart"}`, vars: { app: m[1] ?? "" } }) },
  { method: "PATCH", pattern: /^\/api\/v1\/apps\/([^/]+)\/settings$/, text: (m) => ({ key: "approvals.action.appSettings", vars: { app: m[1] ?? "" } }) },
  { method: "PUT", pattern: /^\/api\/v1\/apps\/([^/]+)\/compose$/, text: (m) => ({ key: "approvals.action.saveCompose", vars: { app: m[1] ?? "" } }) },
  { method: "DELETE", pattern: /^\/api\/v1\/apps\/([^/]+)\/compose$/, text: (m) => ({ key: "approvals.action.resetCompose", vars: { app: m[1] ?? "" } }) },
  { method: "POST", pattern: /^\/api\/v1\/apps\/([^/]+)\/rollback$/, text: (m) => ({ key: "approvals.action.rollbackApp", vars: { app: m[1] ?? "" } }) },
  { method: "POST", pattern: /^\/api\/v1\/apps\/([^/]+)\/repair-permissions$/, text: (m) => ({ key: "approvals.action.repairApp", vars: { app: m[1] ?? "" } }) },
  { method: "POST", pattern: /^\/api\/v1\/backups\/plans\/(\d+)\/run$/, text: (m) => ({ key: "approvals.action.backupRun", vars: { plan: m[1] ?? "" } }) },
  { method: "PUT", pattern: /^\/api\/v1\/files\/text$/, text: (_m, q) => named("approvals.action.saveText", "path", q.get("path")) },
  { method: "POST", pattern: /^\/api\/v1\/files\/mkdir$/, text: (_m, _q, b) => named("approvals.action.mkdir", "path", b.path) },
  { method: "POST", pattern: /^\/api\/v1\/files\/trash$/, text: (_m, _q, b) => named("approvals.action.trash", "path", b.path) },
];

function parseBody(body: string | null): Record<string, unknown> {
  if (!body) return {};
  try {
    const value: unknown = JSON.parse(body);
    return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

function readPath(path: string): string {
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
}

/**
 * What a held request does, in words: the known changes by name ("Uninstall jellyfin and
 * delete its data"), anything else as "Change <area>" using the request preview.
 */
export function describeAction(action: Action): Text {
  const url = new URL(action.path, "http://lar.invalid");
  const path = readPath(url.pathname);
  for (const rule of RULES) {
    const match = rule.method === action.method ? rule.pattern.exec(path) : null;
    if (match) {
      const text = rule.text(match, url.searchParams, parseBody(action.body));
      if (text) return text;
    }
  }
  const area = /^\/api\/v1\/([^/]+)/.exec(path)?.[1] ?? path;
  return { key: action.method === "DELETE" ? "approvals.action.deleteIn" : "approvals.action.change", vars: { area } };
}
