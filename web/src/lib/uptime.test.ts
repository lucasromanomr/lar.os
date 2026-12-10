import { describe, expect, it } from "vitest";
import { formatUptime, formatUptimeShort } from "./uptime";

describe("uptime", () => {
  const long = 3 * 86_400 + 4 * 3_600 + 12 * 60;
  it("formats every unit from the first non-zero one", () => {
    expect(formatUptime(long)).toBe("3 d 4 h 12 min");
    expect(formatUptime(125)).toBe("2 min");
  });

  it("keeps two units in the short form", () => {
    expect(formatUptimeShort(long)).toBe("3 d 4 h");
    expect(formatUptimeShort(4 * 3_600 + 60)).toBe("4 h 1 min");
  });
});
