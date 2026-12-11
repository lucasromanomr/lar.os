// The plan dialog's fields, their checks, and the request they become.
import type { NewPlanDto } from "@/api/generated/NewPlanDto";
import type { PlanDto } from "@/api/generated/PlanDto";
import type { PlanSettingsDto } from "@/api/generated/PlanSettingsDto";
import type { MessageKey } from "@/i18n";
import { WEEKDAYS, type Weekday, isValidTime } from "../weekdays";

/** Everything the dialog edits; numbers stay text while typed. */
export type PlanForm = {
  name: string;
  folder: string;
  password: string;
  confirm: string;
  system: boolean;
  allApps: boolean;
  apps: string[];
  /** One folder per line. */
  folders: string;
  last: string;
  daily: string;
  weekly: string;
  monthly: string;
  stopApps: boolean;
  repeat: "off" | "daily" | "weekly";
  weekday: Weekday;
  /** `HH:MM`, the server's time zone. */
  time: string;
  restoreTest: boolean;
};

export type PlanErrors = Partial<Record<"name" | "folder" | "password" | "confirm" | "retention" | "time", MessageKey>>;

export const MIN_PASSWORD = 12;

export function emptyPlanForm(): PlanForm {
  return {
    name: "", folder: "", password: "", confirm: "", system: true, allApps: true, apps: [], folders: "",
    last: "3", daily: "7", weekly: "4", monthly: "6", stopApps: true,
    repeat: "daily", weekday: "sunday", time: "03:00", restoreTest: true,
  };
}

/** A saved plan's settings in the dialog; folder and password cannot change. */
export function formFromPlan(plan: PlanDto): PlanForm {
  const s = plan.settings;
  const r = s.retention;
  return {
    ...emptyPlanForm(), name: s.name, folder: plan.folder, system: s.system, allApps: s.allApps, apps: [...s.apps],
    folders: s.folders.join("\n"), last: String(r.last), daily: String(r.daily), weekly: String(r.weekly),
    monthly: String(r.monthly), stopApps: s.stopApps, restoreTest: s.restoreTest,
    repeat: s.schedule.enabled ? s.schedule.repeat : "off", time: s.schedule.time,
    weekday: WEEKDAYS.find((d) => d === s.schedule.weekday) ?? "sunday",
  };
}

function count(text: string): number | null {
  const n = Number(text.trim());
  return Number.isInteger(n) && n >= 0 && n <= 100 && text.trim() !== "" ? n : null;
}

/** Folders typed one per line, cleaned of slashes at either end and blank lines. */
export function folderList(text: string): string[] {
  return text.split("\n").map((f) => f.trim().replace(/^\/+|\/+$/g, "")).filter((f) => f !== "");
}

/** Problems the server would refuse too, caught before sending. `creating` checks folder and password. */
export function validatePlan(form: PlanForm, creating: boolean): PlanErrors {
  const errors: PlanErrors = {};
  if (form.name.trim() === "") errors.name = "settings.backups.form.nameMissing";
  const counts = [form.last, form.daily, form.weekly, form.monthly].map(count);
  if (counts.some((n) => n === null)) errors.retention = "settings.backups.form.retentionInvalid";
  else if (counts.every((n) => n === 0)) errors.retention = "errors.backupRetentionEmpty";
  if (form.repeat !== "off" && !isValidTime(form.time)) errors.time = "settings.backups.form.timeInvalid";
  if (!creating) return errors;
  if (folderList(form.folder).length !== 1) errors.folder = "settings.backups.form.folderMissing";
  if ([...form.password].length < MIN_PASSWORD) errors.password = "settings.backups.form.passwordShort";
  else if (form.password !== form.confirm) errors.confirm = "settings.backups.form.passwordMismatch";
  return errors;
}

/** The settings part of the request (call after `validatePlan` found nothing). */
export function planSettings(form: PlanForm): PlanSettingsDto {
  return {
    name: form.name.trim(), system: form.system, allApps: form.allApps, apps: form.allApps ? [] : form.apps,
    folders: folderList(form.folders), stopApps: form.stopApps,
    retention: { last: Number(form.last), daily: Number(form.daily), weekly: Number(form.weekly), monthly: Number(form.monthly) },
    schedule: scheduleOf(form), restoreTest: form.restoreTest,
  };
}

/** The timetable part. "Off" keeps the time typed (or 03:00) for when it is turned on again. */
function scheduleOf(form: PlanForm): PlanSettingsDto["schedule"] {
  const repeat = form.repeat === "weekly" ? "weekly" : "daily";
  const time = isValidTime(form.time) ? form.time : "03:00";
  return { enabled: form.repeat !== "off", repeat, time, ...(repeat === "weekly" ? { weekday: form.weekday } : {}) };
}

/** The body of a new plan. */
export function newPlan(form: PlanForm): NewPlanDto {
  return { settings: planSettings(form), folder: folderList(form.folder)[0] ?? "", password: form.password };
}
