import { describe, expect, it } from "vitest";
import type { ContainerDto } from "@/api/apps";
import { portLabel, primaryAction, statusKey, statusTone } from "./status";

describe("app status", () => {
  it("colours states", () => {
    expect(statusTone("running")).toBe("success");
    expect(statusTone("partial")).toBe("warning");
    expect(statusTone("missing")).toBe("danger");
    expect(statusTone("unknown")).toBe("neutral");
    expect(statusKey("stopped")).toBe("installed.status.stopped");
  });
  it("offers stop while anything runs and start when stopped", () => {
    expect(primaryAction("partial")).toBe("stop");
    expect(primaryAction("stopped")).toBe("start");
    expect(primaryAction("unknown")).toBeNull();
  });
  it("lists published ports", () => {
    const c = { ports: [{ hostPort: 8080, containerPort: 80, protocol: "tcp" }] } as ContainerDto;
    expect(portLabel(c)).toBe("8080 → 80/tcp");
  });
});
