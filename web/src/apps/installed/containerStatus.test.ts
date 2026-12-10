import { describe, expect, it } from "vitest";
import { containerStatusText, parseAge, parseExitCode, parseHealth } from "./containerStatus";

describe("container status", () => {
  it("reads Docker's ages", () => {
    expect(parseAge("Up 2 hours")).toEqual({ amount: 2, unit: "hour" });
    expect(parseAge("Up About an hour (healthy)")).toEqual({ amount: 1, unit: "hour" });
    expect(parseAge("Up Less than a second")).toEqual({ amount: 0, unit: "second" });
    expect(parseAge("Exited (0) 5 minutes ago")).toEqual({ amount: 5, unit: "minute" });
    expect(parseAge("Up 3 weeks")).toEqual({ amount: 3, unit: "week" });
    expect(parseAge("Created")).toBeNull();
  });

  it("reads the exit code and health", () => {
    expect(parseExitCode("Exited (137) 2 days ago")).toBe(137);
    expect(parseExitCode("Up 2 hours")).toBeNull();
    expect(parseHealth("Up 2 hours (unhealthy)")).toBe("unhealthy");
    expect(parseHealth("Up 1 second (health: starting)")).toBe("starting");
    expect(parseHealth("Up 2 hours")).toBeNull();
  });

  it("never shows Docker's own English words", () => {
    expect(containerStatusText({ state: "running", status: "Up 2 hours (healthy)" })).toBe("Running · 2 hours ago · healthy");
    expect(containerStatusText({ state: "exited", status: "Exited (1) 5 minutes ago" })).toBe("Exited · code 1 · 5 minutes ago");
    expect(containerStatusText({ state: "exited", status: "Exited (0) 5 minutes ago" })).toBe("Exited · 5 minutes ago");
    expect(containerStatusText({ state: "created", status: "Created" })).toBe("Created");
  });
});
