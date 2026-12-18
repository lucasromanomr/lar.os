import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import type { SambaStatusDto } from "@/api/generated/SambaStatusDto";
import { RESTART_COMMAND, sambaCardState, setupFailure, setupOutcome } from "./sambaCard";

const running: SambaStatusDto = { installed: true, running: true, needsInclude: false, configPath: "/var/lib/lar/samba/lar.conf" };
const needs = { ...running, needsInclude: true };
const idle = { kind: "idle" } as const;

describe("samba card state", () => {
  it("shows running, stopped and not installed from the status", () => {
    expect(sambaCardState(running, false, idle)).toEqual({ kind: "running" });
    expect(sambaCardState({ ...running, running: false }, false, idle)).toEqual({ kind: "stopped" });
    expect(sambaCardState({ ...running, installed: false }, false, idle)).toEqual({ kind: "missing" });
    expect(sambaCardState({ ...running, installed: false }, true, idle)).toEqual({ kind: "missing" });
  });

  it("offers the button while the include is missing, then shows the attempt", () => {
    expect(sambaCardState(needs, false, idle)).toEqual({ kind: "needsSetup", ready: true });
    expect(sambaCardState(needs, null, idle)).toEqual({ kind: "needsSetup", ready: false });
    expect(sambaCardState(needs, false, { kind: "running" })).toEqual({ kind: "settingUp" });
  });

  it("keeps the manual line for after a failure, and suggests a restart when only the reload failed", () => {
    expect(sambaCardState(needs, false, { kind: "failed", reason: "rejected" })).toEqual({
      kind: "failed",
      reason: "rejected",
      manual: "include = /var/lib/lar/samba/lar.conf",
    });
    expect(sambaCardState({ ...running, running: false }, false, { kind: "failed", reason: "reloadFailed" })).toEqual({
      kind: "failed",
      reason: "reloadFailed",
      manual: RESTART_COMMAND,
    });
  });

  it("in trial mode explains the existing installation instead of offering setup", () => {
    expect(sambaCardState(needs, true, idle)).toEqual({ kind: "trial" });
    expect(sambaCardState(needs, true, { kind: "failed", reason: "generic" })).toEqual({ kind: "trial" });
    expect(sambaCardState(running, true, idle)).toEqual({ kind: "running" });
  });
});

describe("setup outcome", () => {
  it("is fine only when Samba reloaded", () => {
    expect(setupOutcome({ changed: true, reloaded: true })).toBeNull();
    expect(setupOutcome({ changed: false, reloaded: true })).toBeNull();
    expect(setupOutcome({ changed: true, reloaded: false })).toBe("reloadFailed");
  });

  it("maps server codes to specific reasons", () => {
    expect(setupFailure(new ApiError(404, "not_found", "x"))).toBe("noSmbConf");
    expect(setupFailure(new ApiError(400, "invalid", "x"))).toBe("rejected");
    expect(setupFailure(new ApiError(503, "unavailable", "x"))).toBe("toolsMissing");
    expect(setupFailure(new ApiError(409, "conflict", "x"))).toBe("changed");
    expect(setupFailure(new ApiError(500, "internal", "x"))).toBe("generic");
    expect(setupFailure(new Error("boom"))).toBe("generic");
  });
});
