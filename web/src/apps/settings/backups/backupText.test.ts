import { describe, expect, it } from "vitest";
import type { BackupsDto } from "@/api/generated/BackupsDto";
import { failureText, somethingRuns, subjectLabel } from "./backupText";

describe("backupText", () => {
  it("names items", () => {
    const names = new Map([["jellyfin", "Jellyfin"]]);
    expect(subjectLabel({ kind: "app", name: "jellyfin" }, names)).toBe("Jellyfin");
    expect(subjectLabel({ kind: "app", name: "gone" }, names)).toBe("gone");
    expect(subjectLabel({ kind: "folder", name: "Docs/Taxes" }, names)).toBe("Docs/Taxes");
    expect(subjectLabel({ kind: "system", name: "" }, names)).not.toBe("");
  });

  it("words failures by code", () => {
    expect(failureText("backup_engine_missing")).toContain("restic");
    expect(failureText("internal")).toBe(failureText(null));
  });

  it("keeps reading while something runs", () => {
    const idle: BackupsDto = { available: true, busy: false, plans: [], restore: null };
    expect(somethingRuns(null)).toBe(false);
    expect(somethingRuns(idle)).toBe(false);
    expect(somethingRuns({ ...idle, busy: true })).toBe(true);
  });
});
