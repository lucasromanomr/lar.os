// The power schedule as the page edits it: off, daily or weekly, mapped to and from the API.

import type { PowerActionDto } from "@/api/generated/PowerActionDto";
import type { ScheduleDto } from "@/api/generated/ScheduleDto";
import type { ScheduleInputDto } from "@/api/generated/ScheduleInputDto";

import { WEEKDAYS, type Weekday } from "../weekdays";

export { WEEKDAYS, type Weekday, isValidTime, weekdayName } from "../weekdays";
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
