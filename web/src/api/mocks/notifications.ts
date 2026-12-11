// Mock of `/api/v1/notifications`: a few events, a Telegram channel, no mail server yet.
import type { ChannelDto } from "../generated/ChannelDto";
import type { DeliveryDto } from "../generated/DeliveryDto";
import type { DeliveryInputDto } from "../generated/DeliveryInputDto";
import type { NewChannelDto } from "../generated/NewChannelDto";
import type { NotificationDto } from "../generated/NotificationDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString().replace(/\.\d+Z$/, "Z");

let items: NotificationDto[] = [
  { id: 3, category: "security", level: "warning", code: "sign_in_blocked", params: { address: "203.0.113.7", username: "admin" }, message: "5 failed sign-ins", createdAt: ago(4), read: false },
  { id: 2, category: "disks", level: "critical", code: "disk_health_failing", params: { disk: "sdb", model: "WD Red 4TB", issues: "reallocated_sectors" }, message: "sdb failing", createdAt: ago(180), read: false },
  { id: 1, category: "system", level: "info", code: "notification_test", params: { channel: "Celular" }, message: "test", createdAt: ago(60 * 26), read: true },
];
let channels: ChannelDto[] = [
  { id: 1, name: "Celular", kind: "telegram", summary: "-1001234567890", format: null, minLevel: "warning", enabled: true },
];
let delivery: DeliveryDto = { smtp: null, quietHours: { start: 22 * 60, end: 7 * 60 } };

const BASE = "/api/v1/notifications";

function addChannel(body: NewChannelDto): Response {
  if (body.kind === "email" && !body.email?.includes("@")) return failure(400, "email_invalid", "not an email address");
  const summary = body.kind === "email" ? body.email ?? "" : body.kind === "telegram" ? body.chatId ?? "" : new URL(body.url ?? "http://x").host;
  const channel: ChannelDto = {
    id: Math.max(0, ...channels.map((c) => c.id)) + 1, name: body.name, kind: body.kind, summary,
    format: body.kind === "webhook" ? body.format ?? "generic" : null, minLevel: body.minLevel, enabled: true,
  };
  channels = [...channels, channel];
  return json(201, channel);
}

function channelRoute(method: string, id: number, rest: string, body: unknown): Response | undefined {
  const channel = channels.find((c) => c.id === id);
  if (!channel) return failure(404, "not_found", "channel not found");
  if (method === "POST" && rest === "/test") {
    return channel.kind === "email" && !delivery.smtp ? failure(409, "smtp_not_configured", "set up a mail server") : noContent();
  }
  if (method === "DELETE") {
    channels = channels.filter((c) => c.id !== id);
    return noContent();
  }
  if (method === "PATCH") {
    const updated = { ...channel, ...(body as Partial<ChannelDto>) };
    channels = channels.map((c) => (c.id === id ? updated : c));
    return json(200, updated);
  }
  return undefined;
}

function saveDelivery(body: DeliveryInputDto): Response {
  const s = body.smtp;
  delivery = {
    smtp: s ? { host: s.host, port: s.port, security: s.security, username: s.username ?? null, hasPassword: Boolean(s.password) || Boolean(delivery.smtp?.hasPassword), from: s.from } : null,
    quietHours: body.quietHours,
  };
  return json(200, delivery);
}

/** Answers notification requests. */
export const notificationsMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (!path.startsWith(BASE)) return undefined;
  const rest = path.slice(BASE.length);
  if (rest === "" && method === "GET") return json(200, { items, unread: items.filter((n) => !n.read).length });
  if (rest === "" && method === "DELETE") {
    items = [];
    return noContent();
  }
  if (rest === "/read" && method === "POST") {
    items = items.map((n) => ({ ...n, read: true }));
    return noContent();
  }
  if (rest === "/channels") return method === "POST" ? addChannel(body as NewChannelDto) : json(200, channels);
  if (rest === "/delivery") return method === "PUT" ? saveDelivery(body as DeliveryInputDto) : json(200, delivery);
  const channel = /^\/channels\/(\d+)(\/test)?$/.exec(rest);
  if (channel) return channelRoute(method, Number(channel[1]), channel[2] ?? "", body);
  const one = /^\/(\d+)(\/read)?$/.exec(rest);
  if (!one) return undefined;
  const id = Number(one[1]);
  if (!items.some((n) => n.id === id)) return failure(404, "not_found", "notification not found");
  items = one[2] ? items.map((n) => (n.id === id ? { ...n, read: true } : n)) : items.filter((n) => n.id !== id);
  return noContent();
};
