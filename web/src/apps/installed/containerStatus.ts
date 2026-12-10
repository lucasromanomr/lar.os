// Docker reports a container's status as English text ("Up 2 hours (healthy)", "Exited (1) 5
// minutes ago"). This turns it into the UI language: the state, how long ago, and the exit
// code or health when they matter. Anything it cannot read falls back to the state alone.
import type { ContainerDto } from "@/api/apps";
import type { BadgeTone } from "@/design";
import { locale, t } from "@/i18n";

type Unit = "second" | "minute" | "hour" | "day" | "week" | "month" | "year";

/** The age in Docker's wording, as an amount and a unit; null when there is none. */
export function parseAge(status: string): { amount: number; unit: Unit } | null {
  if (/less than a second/i.test(status)) return { amount: 0, unit: "second" };
  const about = status.match(/about an? (minute|hour)/i);
  if (about?.[1]) return { amount: 1, unit: about[1].toLowerCase() as Unit };
  const match = status.match(/\b(\d+|an?) (second|minute|hour|day|week|month|year)s?\b/i);
  if (!match?.[1] || !match[2]) return null;
  const amount = /^an?$/i.test(match[1]) ? 1 : Number(match[1]);
  return { amount, unit: match[2].toLowerCase() as Unit };
}

export function parseExitCode(status: string): number | null {
  const match = status.match(/^Exited \((\d+)\)/i);
  return match?.[1] ? Number(match[1]) : null;
}

export function parseHealth(status: string): "healthy" | "unhealthy" | "starting" | null {
  if (/\(unhealthy\)/i.test(status)) return "unhealthy";
  if (/\(healthy\)/i.test(status)) return "healthy";
  if (/\(health: starting\)/i.test(status)) return "starting";
  return null;
}

const relative = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });

/** Exit code, age and health, in the UI language; what the state alone does not say. */
export function containerStatusDetails(container: Pick<ContainerDto, "status">): string[] {
  const parts: string[] = [];
  const code = parseExitCode(container.status);
  if (code !== null && code !== 0) parts.push(t("installed.container.exitCode", { code }));
  const age = parseAge(container.status);
  if (age) parts.push(relative.format(-age.amount, age.unit));
  const health = parseHealth(container.status);
  if (health) parts.push(t(`installed.container.health.${health}`));
  return parts;
}

/** "Running · 2 hours ago · healthy", "Exited · code 1 · 5 minutes ago", in the UI language. */
export function containerStatusText(container: Pick<ContainerDto, "state" | "status">): string {
  return [t(`installed.container.${container.state}`), ...containerStatusDetails(container)].join(" · ");
}

/** Pill colour of a container's state: green up, orange coming back, red broken, grey otherwise. */
export function containerTone(state: ContainerDto["state"]): BadgeTone {
  if (state === "running") return "success";
  if (state === "restarting") return "warning";
  if (state === "dead") return "danger";
  return "neutral";
}
