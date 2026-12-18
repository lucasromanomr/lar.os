import { describe, expect, it } from "vitest";
import type { BackupsDto } from "@/api/generated/BackupsDto";
import { failureText, somethingRuns, subjectLabel, testText } from "./backupText";

describe("backupText", () => {
  it("names items", () => {
    const names = new Map([["jellyfin", "Jellyfin"]]);
    expect(subjectLabel({ kind: "app", name: "jellyfin" }, names)).toBe("Jellyfin");
    expect(subjectLabel({ kind: "app", name: "gone" }, names)).toBe("gone");
    expect(subjectLabel({ kind: "folder", name: "Docs/Taxes" }, names)).toBe("Docs/Taxes");
    expect(subjectLabel({ kind: "system", name: "" }, names)).not.toBe("");
    expect(subjectLabel({ kind: "appSettings", name: "jellyfin" }, names)).toContain("Jellyfin");
    expect(subjectLabel({ kind: "appList", name: "" }, names)).not.toBe("");
    expect(subjectLabel({ kind: "files", name: "" }, names)).not.toBe("");
  });

  it("words a restore test", () => {
    const failed = testText({ at: "2026-12-01T03:00:00Z", passed: false, code: "backup_test_stale_items", restored: null, stale: [] }, "en");
    expect(failed).toContain("no recent copy");
    const checked = { at: "2026-12-01T03:00:00Z", passed: true, code: null, restored: null, stale: [] };
    expect(testText(checked, "en")).toMatch(/^Repository checked/);
    expect(testText({ ...checked, restored: { kind: "system", name: "" } }, "en")).toMatch(/^Restore verified/);
  });

  it("words failures by code", () => {
    expect(failureText("backup_engine_missing")).toContain("restic");
    expect(failureText("internal")).toBe(failureText(null));
  });

  it("keeps reading while something runs", () => {
    const idle: BackupsDto = { available: true, busy: false, plans: [], restore: null, testingPlanId: null };
    expect(somethingRuns(null)).toBe(false);
    expect(somethingRuns(idle)).toBe(false);
    expect(somethingRuns({ ...idle, busy: true })).toBe(true);
    expect(somethingRuns({ ...idle, testingPlanId: 1 })).toBe(true);
  });
});
