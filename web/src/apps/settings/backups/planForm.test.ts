import { describe, expect, it } from "vitest";
import type { PlanDto } from "@/api/generated/PlanDto";
import { emptyPlanForm, folderList, formFromPlan, newPlan, validatePlan } from "./planForm";

const filled = { ...emptyPlanForm(), name: " Daily ", folder: "/Volumes/Disk/Backups/", password: "a long secret phrase", confirm: "a long secret phrase" };

describe("planForm", () => {
  it("checks a new plan's folder and password", () => {
    expect(validatePlan(emptyPlanForm(), true)).toEqual({
      name: "settings.backups.form.nameMissing",
      folder: "settings.backups.form.folderMissing",
      password: "settings.backups.form.passwordShort",
    });
    expect(validatePlan({ ...filled, confirm: "other" }, true)).toEqual({ confirm: "settings.backups.form.passwordMismatch" });
    expect(validatePlan(filled, true)).toEqual({});
  });

  it("checks the retention numbers", () => {
    expect(validatePlan({ ...filled, daily: "x" }, false).retention).toBe("settings.backups.form.retentionInvalid");
    expect(validatePlan({ ...filled, daily: "101" }, false).retention).toBe("settings.backups.form.retentionInvalid");
    const none = { ...filled, last: "0", daily: "0", weekly: "0", monthly: "0" };
    expect(validatePlan(none, false).retention).toBe("errors.backupRetentionEmpty");
  });

  it("builds the request", () => {
    const body = newPlan({ ...filled, profile: "custom", allApps: false, apps: ["jellyfin"], folders: "Documents\n\n /Photos/ " });
    expect(body.folder).toBe("Volumes/Disk/Backups");
    expect(body.settings).toMatchObject({ name: "Daily", allApps: false, apps: ["jellyfin"], folders: ["Documents", "Photos"] });
    expect(body.settings.retention).toEqual({ last: 3, daily: 7, weekly: 4, monthly: 6 });
    expect(newPlan({ ...filled, apps: ["x"] }).settings.apps).toEqual([]);
    expect(body.settings.schedule).toEqual({ enabled: true, repeat: "daily", time: "03:00" });
    expect(body.settings.restoreTest).toBe(true);
  });

  it("omits hidden choices after switching from a custom plan", () => {
    const selection = { ...filled, system: false, allApps: false, apps: ["media"], folders: "Documents", stopApps: true };
    expect(newPlan({ ...selection, profile: "system" }).settings).toMatchObject({
      system: true, allApps: false, apps: [], folders: [], stopApps: false,
    });
    expect(newPlan({ ...selection, profile: "appSettings" }).settings).toMatchObject({
      system: true, allApps: true, apps: [], folders: [], stopApps: false,
    });
    expect(newPlan({ ...selection, profile: "full" }).settings).toMatchObject({
      system: true, allApps: true, apps: [], folders: [], stopApps: true,
    });
  });

  it("checks and sends the timetable", () => {
    expect(validatePlan({ ...filled, time: "25:00" }, true).time).toBe("settings.backups.form.timeInvalid");
    expect(validatePlan({ ...filled, repeat: "off", time: "" }, true)).toEqual({});
    expect(newPlan({ ...filled, repeat: "weekly", weekday: "monday", time: "01:30" }).settings.schedule)
      .toEqual({ enabled: true, repeat: "weekly", weekday: "monday", time: "01:30" });
    expect(newPlan({ ...filled, repeat: "monthly", dayOfMonth: "31" }).settings.schedule).toEqual({ enabled: true, repeat: "monthly", dayOfMonth: 31, time: "03:00" });
    expect(validatePlan({ ...filled, repeat: "monthly", dayOfMonth: "32" }, false).dayOfMonth).toBe("settings.backups.form.dayInvalid");
    expect(newPlan({ ...filled, repeat: "off", time: "" }).settings.schedule).toEqual({ enabled: false, repeat: "daily", time: "03:00" });
  });

  it("splits folders and reads a saved plan back", () => {
    expect(folderList("a\n b/ \n")).toEqual(["a", "b"]);
    const plan: PlanDto = {
      id: 1, folder: "B", createdAt: "", lastRun: null, nextRun: null, lastTest: null,
      settings: { name: "N", system: false, allApps: true, apps: [], folders: ["D"], stopApps: false,
        retention: { last: 1, daily: 0, weekly: 0, monthly: 2 },
        schedule: { enabled: true, repeat: "weekly", weekday: "friday", time: "22:15" }, restoreTest: false },
    };
    expect(formFromPlan(plan)).toMatchObject({
      name: "N", folder: "B", folders: "D", last: "1", monthly: "2", stopApps: false,
      repeat: "weekly", weekday: "friday", time: "22:15", restoreTest: false,
    });
    const off = { ...plan, settings: { ...plan.settings, schedule: { enabled: false, repeat: "daily" as const, time: "03:00" } } };
    expect(formFromPlan(off).repeat).toBe("off");
  });
});
