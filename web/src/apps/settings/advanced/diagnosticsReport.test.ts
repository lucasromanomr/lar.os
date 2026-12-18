import { describe, expect, it } from "vitest";
import { buildReport, type ReportParts, reportFileName } from "./diagnosticsReport";

const parts: ReportParts = {
  generatedAt: new Date("2026-12-11T00:30:00Z"),
  version: "0.3.0",
  summary: { hostname: "lar pi", uptimeSeconds: 172_800, load: [0.5, 0.4, 0.3], memoryTotalBytes: 8 * 1024 ** 3, memoryUsedBytes: 2 * 1024 ** 3, trial: false },
  metrics: null,
  apps: [],
  larLog: [{ at: "2026-12-11T00:29:00Z", priority: "error", identifier: "lar", message: "docker is not answering", target: "lar::docker", fields: [{ key: "retry", value: "true" }] }],
  kernelLog: null,
};

describe("buildReport", () => {
  it("writes each part under its heading", () => {
    const text = buildReport(parts);
    expect(text).toContain("LarOS support report, 2026-12-11T00:30:00.000Z");
    expect(text).toContain("version: 0.3.0");
    expect(text).toContain("uptime: 2.0 days");
    expect(text).toContain("memory: 2048 MiB used of 8192 MiB");
    expect(text).toContain("2026-12-11T00:29:00Z error lar::docker: docker is not answering retry=true");
  });

  it("marks parts that could not be read and empty ones", () => {
    const text = buildReport(parts);
    expect(text).toContain("== Resources ==\n(could not be read)");
    expect(text).toContain("== Apps ==\n(none)");
    expect(text).toContain("== Kernel log ==\n(could not be read)");
  });
});

describe("reportFileName", () => {
  it("names the file after the host and the time, without unsafe characters", () => {
    expect(reportFileName(parts)).toBe("laros-report-larpi-20261211-0030.txt");
    expect(reportFileName({ ...parts, summary: null })).toBe("laros-report-server-20261211-0030.txt");
  });
});
