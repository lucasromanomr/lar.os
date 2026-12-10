import { describe, expect, it } from "vitest";
import { logLevel } from "./logLevel";

describe("logLevel", () => {
  it("reads the usual level words", () => {
    expect(logLevel({ text: "2026-12-10 10:00:00 ERROR upstream timed out", source: "stderr" })).toBe("error");
    expect(logLevel({ text: "[WARNING] slow disk", source: "stdout" })).toBe("warn");
    expect(logLevel({ text: "ts=1 level=debug msg=tick", source: "stdout" })).toBe("debug");
    expect(logLevel({ text: "INFO started", source: "stdout" })).toBe("info");
  });

  it("ignores level words inside other words and far into the line", () => {
    expect(logLevel({ text: "information about errors", source: "stdout" })).toBeNull();
    expect(logLevel({ text: `${"x".repeat(90)} ERROR`, source: "stdout" })).toBeNull();
  });

  it("treats stderr without a level as a warning", () => {
    expect(logLevel({ text: "something odd", source: "stderr" })).toBe("warn");
  });
});
