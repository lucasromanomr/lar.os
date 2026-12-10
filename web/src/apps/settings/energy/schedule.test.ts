import { describe, expect, it } from "vitest";
import type { ScheduleDto } from "@/api/generated/ScheduleDto";
import { isValidTime, scheduleForm, scheduleInput, weekdayName } from "./schedule";

const SAVED: ScheduleDto = { enabled: true, action: "restart", repeat: "weekly", weekday: "sunday", time: "04:00", nextRun: null, utcOffset: 0 };

describe("schedule form", () => {
  it("round-trips a weekly schedule", () => {
    const form = scheduleForm(SAVED);
    expect(form).toEqual({ mode: "weekly", action: "restart", time: "04:00", weekday: "sunday" });
    expect(scheduleInput(form)).toEqual({ enabled: true, action: "restart", repeat: "weekly", weekday: "sunday", time: "04:00" });
  });

  it("turns a disabled schedule into off and back", () => {
    const form = scheduleForm({ ...SAVED, enabled: false });
    expect(form.mode).toBe("off");
    expect(scheduleInput(form)).toEqual({ enabled: false, action: "restart", repeat: "daily", time: "04:00" });
  });

  it("drops the weekday for daily", () => {
    expect(scheduleInput({ mode: "daily", action: "shutdown", time: "23:30", weekday: "friday" })).toEqual({ enabled: true, action: "shutdown", repeat: "daily", time: "23:30" });
  });

  it("checks the time and names weekdays", () => {
    expect(isValidTime("04:00")).toBe(true);
    expect(isValidTime("24:00")).toBe(false);
    expect(isValidTime("4:00")).toBe(false);
    expect(weekdayName("monday", "en")).toBe("Monday");
    expect(weekdayName("sunday", "pt-BR")).toBe("domingo");
  });
});
