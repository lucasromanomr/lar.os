import { describe, expect, it } from "vitest";
import { actionKey, creationText, installCommand, powerActions, problemKeys, stateLook } from "./vmText";

describe("vmText", () => {
  it("offers only the actions that fit the state", () => {
    expect(powerActions("shutOff")).toEqual(["start"]);
    expect(powerActions("running")).toEqual(["shutdown", "restart", "forceOff"]);
    expect(powerActions("busy")).toEqual(["forceOff"]);
    expect(actionKey("start", "paused")).toBe("vms.action.resume");
    expect(actionKey("start", "shutOff")).toBe("vms.action.start");
  });

  it("words creation stages", () => {
    expect(creationText({ name: "h", stage: "downloading", percent: 40, errorCode: null })).toBe("Downloading 40%");
    expect(creationText({ name: "h", stage: "downloading", percent: null, errorCode: null })).toBe("Downloading…");
    expect(creationText({ name: "h", stage: "failed", percent: null, errorCode: "x" })).toBe("Failed");
  });

  it("colours states", () => {
    expect(stateLook("running").tone).toBe("success");
    expect(stateLook("crashed").key).toBe("vms.state.crashed");
  });

  it("words known problems and falls back for new ones", () => {
    expect(problemKeys("vms_libvirt_missing").title).toBe("vms.problem.vmsLibvirtMissing");
    expect(problemKeys("vms_from_the_future").title).toBe("vms.problem.unknown");
  });

  it("gives the install line only when packages would help", () => {
    expect(installCommand("aarch64", ["vms_libvirt_missing"])).toContain("qemu-efi-aarch64");
    expect(installCommand("x86_64", ["vms_virtualization_off", "vms_qemu_missing"])).toContain("ovmf");
    expect(installCommand("x86_64", ["vms_virtualization_off"])).toBeNull();
    expect(installCommand("armv7l", ["vms_arch_unsupported"])).toBeNull();
  });
});
