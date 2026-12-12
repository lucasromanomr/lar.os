import type { AutomationActionDto } from "@/api/generated/AutomationActionDto";
import type { AutomationDto } from "@/api/generated/AutomationDto";
import type { NewAutomationDto } from "@/api/generated/NewAutomationDto";
import type { AutomationTriggerDto } from "@/api/generated/AutomationTriggerDto";
import { type ArchiveDisk, archiveSource } from "./archive";
import { t } from "@/i18n";
import { minutesToTime, timeToMinutes } from "../notifications/form";

export const WHEN = ["daily", "every", "above", "appDown"] as const;
export const THEN = ["notify", "restart", "start", "stop", "archive"] as const;
export const METRICS = ["cpu", "memory", "temperature", "disk"] as const;
/** Day sets offered: bit 0 = Monday ... bit 6 = Sunday. */
export const DAY_SETS = { all: 127, weekdays: 31, weekend: 96 } as const;

export type When = (typeof WHEN)[number];
export type Then = (typeof THEN)[number];
export type DaySet = keyof typeof DAY_SETS;

/** The add dialog's fields, all as typed text until saved. */
export type AutomationForm = {
  name: string;
  when: When;
  time: string;
  days: DaySet;
  hours: string;
  metric: (typeof METRICS)[number];
  limit: string;
  minutes: string;
  watched: string;
  then: Then;
  target: string;
  age: string;
  source: string;
  destination: ArchiveDisk | null;
};

export const EMPTY_AUTOMATION: AutomationForm = {
  age: "30", source: "", destination: null,
  name: "", when: "daily", time: "04:00", days: "all", hours: "6", metric: "cpu", limit: "90", minutes: "5", watched: "", then: "notify", target: "",
};

const whole = (s: string) => (/^\d+$/.test(s.trim()) ? Number(s) : null);

function trigger(f: AutomationForm): AutomationTriggerDto | null {
  switch (f.when) {
    case "daily": {
      const minute = timeToMinutes(f.time);
      return minute === null ? null : { kind: "daily", minute, days: DAY_SETS[f.days] };
    }
    case "every": {
      const hours = whole(f.hours);
      return hours === null ? null : { kind: "every", hours };
    }
    case "above": {
      const limit = Number(f.limit.replace(",", "."));
      const minutes = whole(f.minutes);
      return !f.limit.trim() || Number.isNaN(limit) || minutes === null ? null : { kind: "above", metric: f.metric, limit, minutes };
    }
    case "appDown":
      return f.watched ? { kind: "appDown", app: f.watched } : null;
  }
}

/** The body to send, or null while something required is missing. The server checks the ranges. */
export function automationInput(f: AutomationForm): NewAutomationDto | null {
  const when = trigger(f);
  if (!f.name.trim() || !when) return null;
  if (f.then === "archive") {
    const days = whole(f.age);
    if (!["daily", "every"].includes(f.when) || !days || days > 3650 || !archiveSource(f.source) || !f.destination) return null;
    const archive = { ...f.destination, source: f.source, days };
    return { name: f.name.trim(), trigger: when, action: { kind: "archive", archive } };
  }
  if (f.then !== "notify" && !f.target) return null;
  const action: AutomationActionDto = f.then === "notify" ? { kind: "notify" } : { kind: f.then, app: f.target };
  return { name: f.name.trim(), trigger: when, action };
}

const daySet = (bits: number | undefined) => (Object.entries(DAY_SETS).find(([, v]) => v === bits)?.[0] ?? "all") as DaySet;

/** "Every day at 04:00 → restart Immich", in the user's language; `appName` maps ids to names. */
export function describeAutomation(a: AutomationDto, appName: (id: string) => string): string {
  const tr = a.trigger;
  const when =
    tr.kind === "daily" ? t("settings.automations.desc.daily", { days: t(`settings.automations.days.${daySet(tr.days)}`), time: minutesToTime(tr.minute ?? 0) })
    : tr.kind === "every" ? t("settings.automations.desc.every", { hours: tr.hours ?? 0 })
    : tr.kind === "above" ? t("settings.automations.desc.above", {
        metric: t(`settings.automations.metric.${(tr.metric ?? "cpu") as "cpu"}`),
        limit: tr.metric === "temperature" ? `${tr.limit} °C` : `${tr.limit}%`, minutes: tr.minutes ?? 0 })
    : t("settings.automations.desc.appDown", { app: appName(tr.app ?? "") });
  const archive = a.action.archive;
  const then = archive ? t("settings.automations.desc.archive", { ...archive }) : t(`settings.automations.desc.${a.action.kind as Then}`, { app: appName(a.action.app ?? "") });
  return `${when} → ${then}`;
}
