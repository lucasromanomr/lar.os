import { describe, expect, it } from "vitest";
import { checkServerName } from "./serverName";

describe("checkServerName", () => {
  it("trims and accepts a normal name", () => {
    expect(checkServerName("  Casa da Vó ")).toEqual({ ok: true, value: "Casa da Vó" });
  });

  it("refuses empty, too long and control characters", () => {
    expect(checkServerName("   ")).toEqual({ ok: false, error: "settings.general.name.empty" });
    expect(checkServerName("x".repeat(64))).toEqual({ ok: false, error: "settings.general.name.tooLong" });
    expect(checkServerName("a\tb")).toEqual({ ok: false, error: "settings.general.name.invalid" });
  });

  it("counts characters, not UTF-16 units", () => {
    expect(checkServerName("🏠".repeat(63)).ok).toBe(true);
  });
});
