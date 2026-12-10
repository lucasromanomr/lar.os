import { describe, expect, it } from "vitest";
import { formatBytes, formatCelsius, formatPercent, formatRate, splitDuration, usagePercent } from "./format";

describe("formatBytes", () => {
  it("picks the largest binary unit below 1024", () => {
    expect(formatBytes(0, "en")).toBe("0 B");
    expect(formatBytes(1023, "en")).toBe("1,023 B");
    expect(formatBytes(1536, "en")).toBe("1.5 KB");
    expect(formatBytes(8 * 1024 ** 3, "en")).toBe("8 GB");
    expect(formatBytes(250 * 1024 ** 2, "en")).toBe("250 MB");
  });

  it("follows the locale's decimal separator", () => {
    expect(formatBytes(1536, "pt-BR")).toBe("1,5 KB");
  });

  it("treats negative input as zero", () => {
    expect(formatBytes(-5, "en")).toBe("0 B");
  });
});

describe("formatRate", () => {
  it("adds per second", () => {
    expect(formatRate(2048, "en")).toBe("2 KB/s");
  });
});

describe("formatPercent", () => {
  it("keeps one decimal only for small values", () => {
    expect(formatPercent(3.25, "en")).toBe("3.3%");
    expect(formatPercent(42.6, "en")).toBe("43%");
  });
});

describe("formatCelsius", () => {
  it("rounds to whole degrees", () => {
    expect(formatCelsius(51.7, "en")).toMatch(/^52\s?°C$/);
  });
});

describe("usagePercent", () => {
  it("guards against zero totals and overflow", () => {
    expect(usagePercent(5, 0)).toBe(0);
    expect(usagePercent(1, 4)).toBe(25);
    expect(usagePercent(9, 4)).toBe(100);
  });
});

describe("splitDuration", () => {
  it("splits seconds into days, hours and minutes", () => {
    expect(splitDuration(90_061)).toEqual({ days: 1, hours: 1, minutes: 1 });
    expect(splitDuration(59)).toEqual({ days: 0, hours: 0, minutes: 0 });
  });
});
