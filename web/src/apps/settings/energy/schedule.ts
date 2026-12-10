// The power schedule as the page edits it: off, daily or weekly, mapped to and from the API.

import type { PowerActionDto } from "@/api/generated/PowerActionDto";
import type { ScheduleDto } from "@/api/generated/ScheduleDto";
import type { ScheduleInputDto } from "@/api/generated/ScheduleInputDto";

export const WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"] as const;
export type Weekday = (typeof WEEKDAYS)[number];
export type ScheduleMode = "off" | "daily" | "weekly";

export type ScheduleForm = { mode: ScheduleMode; action: PowerActionDto; time: string; weekday: Weekday };

/** Form values of a saved schedule; a disabled one keeps its action and time for next time. */
export function scheduleForm(schedule: ScheduleDto): ScheduleForm {
  const weekday = WEEKDAYS.find((d) => d === schedule.weekday) ?? "sunday";
  return { mode: schedule.enabled ? schedule.repeat : "off", action: schedule.action, time: schedule.time, weekday };
}

/** Body of `PUT /schedule`. "off" saves a disabled daily schedule with the same action and time. */
export function scheduleInput(form: ScheduleForm): ScheduleInputDto {
  const repeat = form.mode === "weekly" ? "weekly" : "daily";
  return {
    enabled: form.mode !== "off",
    action: form.action,
    repeat,
    time: form.time,
    ...(repeat === "weekly" ? { weekday: form.weekday } : {}),
  };
}

/** `HH:MM` on a 24-hour clock. */
export function isValidTime(time: string): boolean {
  return /^([01]\d|2[0-3]):[0-5]\d$/.test(time);
}

/** Localized weekday name: 2024-01-01 was a Monday, so day `i` of WEEKDAYS is January `1 + i`. */
export function weekdayName(day: Weekday, locale: string): string {
  const date = new Date(Date.UTC(2024, 0, 1 + WEEKDAYS.indexOf(day)));
  return new Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" }).format(date);
}
