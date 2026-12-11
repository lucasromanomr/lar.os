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
    const body = newPlan({ ...filled, allApps: false, apps: ["jellyfin"], folders: "Documents\n\n /Photos/ " });
    expect(body.folder).toBe("Volumes/Disk/Backups");
    expect(body.settings).toMatchObject({ name: "Daily", allApps: false, apps: ["jellyfin"], folders: ["Documents", "Photos"] });
    expect(body.settings.retention).toEqual({ last: 3, daily: 7, weekly: 4, monthly: 6 });
    expect(newPlan({ ...filled, apps: ["x"] }).settings.apps).toEqual([]);
  });

  it("splits folders and reads a saved plan back", () => {
    expect(folderList("a\n b/ \n")).toEqual(["a", "b"]);
    const plan: PlanDto = {
      id: 1, folder: "B", createdAt: "", lastRun: null,
      settings: { name: "N", system: false, allApps: true, apps: [], folders: ["D"], stopApps: false,
        retention: { last: 1, daily: 0, weekly: 0, monthly: 2 } },
    };
    expect(formFromPlan(plan)).toMatchObject({ name: "N", folder: "B", folders: "D", last: "1", monthly: "2", stopApps: false });
  });
});
