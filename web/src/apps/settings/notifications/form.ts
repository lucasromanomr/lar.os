import type { NewChannelDto } from "@/api/generated/NewChannelDto";
import type { SmtpDto } from "@/api/generated/SmtpDto";
import type { SmtpInputDto } from "@/api/generated/SmtpInputDto";

export const KINDS = ["telegram", "email", "webhook"] as const;
export type ChannelKind = (typeof KINDS)[number];
export const LEVELS = ["info", "warning", "critical"] as const;
export type Level = (typeof LEVELS)[number];
export const FORMATS = ["generic", "discord", "slack", "ntfy"] as const;
export type WebhookFormat = (typeof FORMATS)[number];
export const SECURITIES = ["starttls", "tls", "none"] as const;
export type Security = (typeof SECURITIES)[number];

/** What the add-channel dialog holds while being filled in. */
export type ChannelForm = {
  name: string;
  kind: ChannelKind;
  minLevel: Level;
  email: string;
  url: string;
  format: WebhookFormat;
  botToken: string;
  chatId: string;
};

export const EMPTY_CHANNEL: ChannelForm = {
  name: "", kind: "telegram", minLevel: "warning", email: "", url: "", format: "generic", botToken: "", chatId: "",
};

/** The request body, or `null` while a field the kind needs is empty. The server checks shapes. */
export function channelInput(f: ChannelForm): NewChannelDto | null {
  const name = f.name.trim();
  if (!name) return null;
  const base = { name, kind: f.kind, minLevel: f.minLevel };
  switch (f.kind) {
    case "email":
      return f.email.trim() ? { ...base, email: f.email.trim() } : null;
    case "webhook":
      return f.url.trim() ? { ...base, url: f.url.trim(), format: f.format } : null;
    case "telegram":
      return f.botToken.trim() && f.chatId.trim() ? { ...base, botToken: f.botToken.trim(), chatId: f.chatId.trim() } : null;
  }
}

/** The mail server form; the password field starts empty and empty means "keep the saved one". */
export type MailForm = { host: string; port: string; security: Security; username: string; password: string; from: string };

/** The usual port for each kind of protection. */
export const DEFAULT_PORT: Record<Security, string> = { starttls: "587", tls: "465", none: "25" };

export function mailForm(saved: SmtpDto | null): MailForm {
  if (!saved) return { host: "", port: DEFAULT_PORT.starttls, security: "starttls", username: "", password: "", from: "" };
  return {
    host: saved.host,
    port: String(saved.port),
    security: (SECURITIES as readonly string[]).includes(saved.security) ? (saved.security as Security) : "starttls",
    username: saved.username ?? "",
    password: "",
    from: saved.from,
  };
}

/** The request body, or `null` while the host, a valid port or the sender is missing. */
export function mailInput(f: MailForm): SmtpInputDto | null {
  const port = Number(f.port);
  if (!f.host.trim() || !f.from.trim() || !Number.isInteger(port) || port < 1 || port > 65_535) return null;
  const input: SmtpInputDto = { host: f.host.trim(), port, security: f.security, from: f.from.trim() };
  if (f.username.trim()) input.username = f.username.trim();
  if (f.password) input.password = f.password;
  return input;
}

/** `"22:30"` → 1350; `null` for anything else. */
export function timeToMinutes(time: string): number | null {
  const match = /^(\d{2}):(\d{2})$/.exec(time);
  if (!match) return null;
  const h = Number(match[1]);
  const m = Number(match[2]);
  return h < 24 && m < 60 ? h * 60 + m : null;
}

/** 1350 → `"22:30"`. */
export function minutesToTime(minutes: number): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(minutes / 60) % 24)}:${pad(minutes % 60)}`;
}
