import { describe, expect, it } from "vitest";
import type { VmSupportDto } from "@/api/generated/VmSupportDto";
import { canSend, defaults, memoryChoices, toRequest } from "./newVmForm";

const pi: VmSupportDto = { ready: true, arch: "aarch64", problems: [], cpus: 4, memoryMib: 8052, homeInterface: "eth0" };

describe("newVmForm", () => {
  it("starts Home Assistant with room for it", () => {
    const form = defaults(pi, "homeAssistant");
    expect(form).toMatchObject({ name: "home-assistant", vcpus: "2", memoryMib: "4096", diskGib: "32", network: "home" });
    expect(toRequest(form)).toEqual({
      name: "home-assistant", vcpus: 2, memoryMib: 4096, diskGib: 32,
      source: { kind: "image", image: "homeAssistant" }, network: "home",
    });
  });

  it("keeps memory below what the server needs", () => {
    expect(memoryChoices(pi)).toEqual([512, 1024, 2048, 3072, 4096, 6144]);
    const small = { ...pi, memoryMib: 2048, homeInterface: null };
    expect(defaults(small, "homeAssistant")).toMatchObject({ memoryMib: "1024", network: "private" });
  });

  it("needs an ISO path and a name for installers", () => {
    const form = defaults(pi, "iso");
    expect(canSend(form)).toBe(false);
    const filled = { ...form, name: "debian", isoPath: "/isos/debian.iso" };
    expect(canSend(filled)).toBe(true);
    expect(toRequest(filled).source).toEqual({ kind: "iso", path: "isos/debian.iso" });
    expect(canSend({ ...filled, diskGib: "2.5" })).toBe(false);
  });
});
