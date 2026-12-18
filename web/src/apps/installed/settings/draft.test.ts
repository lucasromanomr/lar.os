import { describe, expect, it } from "vitest";
import type { AppSettingsDto } from "@/api/appJobs";
import { draftOf, gpuSummary, parseMemory, patchOf, restartsApp, toggleReadOnly } from "./draft";

const saved: AppSettingsDto = { autoUpdate: false, openInWindow: false, restart: "file", memoryMib: 512, readOnly: ["/a"], network: "default", gpu: "none", imagePolicy: "follow", imageTags: [], binds: ["/a", "/b"],
  displayName: null, iconUrl: null, ports: [], env: [], volumes: [], labels: [], services: ["web"], filePorts: [], fileServices: [], notes: null };

describe("app settings draft", () => {
  it("starts from the saved settings and sends nothing unchanged", () => {
    const draft = draftOf(saved);
    expect(draft.memoryMib).toBe("512");
    expect(patchOf(saved, draft)).toEqual({});
  });

  it("sends only what changed", () => {
    const draft = { ...draftOf(saved), autoUpdate: true, network: "shared" as const, readOnly: ["/a", "/b"], memoryMib: "" };
    const patch = patchOf(saved, draft);
    expect(patch).toEqual({ autoUpdate: true, network: "shared", readOnly: ["/a", "/b"], memoryMib: 0 });
    expect(restartsApp({ autoUpdate: true })).toBe(false);
    expect(patchOf(saved, { ...draftOf(saved), openInWindow: true })).toEqual({ openInWindow: true });
    expect(restartsApp({ openInWindow: true, autoUpdate: false })).toBe(false);
    expect(typeof patch !== "string" && restartsApp(patch)).toBe(true);
  });

  it("checks the memory limit", () => {
    expect(parseMemory("")).toBe(0);
    expect(parseMemory(" 256 ")).toBe(256);
    expect(parseMemory("8")).toBeNull();
    expect(parseMemory("1.5")).toBeNull();
    expect(patchOf(saved, { ...draftOf(saved), memoryMib: "lots" })).toBe("memory");
  });

  it("sends the GPU mode and summarises the hardware", () => {
    expect(patchOf(saved, { ...draftOf(saved), gpu: "auto" })).toEqual({ gpu: "auto" });
    const gpu = { renderNodes: ["/dev/dri/renderD128"], videoDevices: ["/dev/video19"], groups: [993], nvidia: true, available: true };
    expect(gpuSummary(gpu)).toBe("NVIDIA, renderD128, video19");
  });

  it("sends the image policy", () => {
    expect(patchOf(saved, { ...draftOf(saved), imagePolicy: "pinned" })).toEqual({ imagePolicy: "pinned" });
    expect(restartsApp({ imagePolicy: "pinned" })).toBe(true);
  });

  it("toggles read-only folders", () => {
    expect(toggleReadOnly(["/a"], "/b", true)).toEqual(["/a", "/b"]);
    expect(toggleReadOnly(["/a", "/b"], "/a", false)).toEqual(["/b"]);
    expect(toggleReadOnly(["/a"], "/a", true)).toEqual(["/a"]);
  });
});
