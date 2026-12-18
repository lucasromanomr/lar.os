import { describe, expect, it } from "vitest";
import { notificationTarget, targetLabel } from "./notificationAction";

const target = (code: string, params: Record<string, string> = {}) => notificationTarget({ code, params });

describe("notificationTarget", () => {
  it("opens the app an app job or an app-down automation is about", () => {
    expect(target("app_job_installed", { app: "Photos", app_id: "photos" })).toEqual({ kind: "app", appId: "photos" });
    expect(target("app_job_failed", { app: "Photos" })).toEqual({ kind: "app", appId: undefined });
    expect(target("automation_app_down", { app: "wiki" })).toEqual({ kind: "app", appId: "wiki" });
  });

  it("maps system events to their Settings page", () => {
    const page = (code: string) => {
      const found = target(code);
      return found?.kind === "settings" ? found.page : found?.kind;
    };
    expect(page("disk_health_failing")).toBe("storage");
    expect(page("automation_disk_high")).toBe("storage");
    expect(page("backup_trial_passed")).toBe("backups");
    expect(page("archive_incomplete")).toBe("automations");
    expect(page("ddns_failed")).toBe("remote");
    expect(page("agent_approval_requested")).toBe("api");
    expect(page("ups_on_battery")).toBe("energy");
    expect(page("home_space_high")).toBe("users");
    expect(page("automation_cpu_high")).toBe("monitor");
  });

  it("opens Files at the inbox that received a file", () => {
    expect(target("file_request_received", { folder: "Taxes 2026" })).toEqual({ kind: "files", dir: "Taxes 2026" });
    expect(target("file_request_received")).toBeNull();
  });

  it("has nothing to open for removed apps, reminders, tests and unknown codes", () => {
    for (const code of ["app_job_removed", "automation_reminder", "notification_test", "sign_in_blocked", "event"]) {
      expect(target(code)).toBeNull();
    }
  });

  it("words the action with the place's name", () => {
    expect(targetLabel({ kind: "settings", page: "backups", place: "settings.backups" })).toBe("Open Backups");
    expect(targetLabel({ kind: "files", dir: "x" })).toBe("Open Files");
  });
});
