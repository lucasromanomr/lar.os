import { describe, expect, it } from "vitest";
import type { ViewLine } from "./logFeed";
import { cleanLogText, groupLines, matchesFilters, type LevelFilter } from "./logRows";
import { defaultLogDates, localIso } from "./logTime";
import { stripAnsi } from "./stripAnsi";

const line: ViewLine = {
  at: "2026-12-11T12:00:30.377Z", service: "lar", source: "stdout", origin: "app", level: "info",
  text: "app catalog refreshed", target: "lar::store_wiring", fields: [{ key: "apps", value: "266" }],
};

describe("ANSI cleanup", () => {
  it("removes CSI styling and OSC hyperlinks terminated by BEL or ST", () => {
    expect(stripAnsi("\x1b[2m INFO\x1b[0m \x1b]8;;https://example.com\x07link\x1b]8;;\x1b\\")).toBe(" INFO link");
    expect(stripAnsi("\x9b31mred\x9b0m \x9dlabel\x9cplain")).toBe("red plain");
    expect(stripAnsi("ordinary output")).toBe("ordinary output");
  });
});

describe("log rows", () => {
  it("groups adjacent repeats with equivalent fields on the same local day", () => {
    const lastAt = "2026-12-11T12:00:31Z";
    const repeat = { ...line, at: lastAt, fields: [{ key: "apps", value: "266" }] };
    const changed = { ...line, fields: [{ key: "apps", value: "267" }] };
    const tomorrow = { ...line, at: "2026-12-12T12:00:30Z" };
    expect(groupLines([line, repeat, changed, line, tomorrow])).toEqual([
      { line, start: 0, end: 2, lastAt, day: defaultLogDates.day(line.at) },
      { line: changed, start: 2, end: 3, day: defaultLogDates.day(line.at) },
      { line, start: 3, end: 4, day: defaultLogDates.day(line.at) },
      { line: tomorrow, start: 4, end: 5, day: defaultLogDates.day(tomorrow.at) },
    ]);
  });

  it("does not combine rows with different levels, targets, or origins", () => {
    expect(groupLines([line, { ...line, level: "warn" }, line, { ...line, target: "other" }, line, { ...line, origin: "system" }])).toHaveLength(6);
  });

  it("filters by severity thresholds, debug alone, and journal origin", () => {
    const levels = ["debug", "info", "warn", "error"] as const;
    const entries = levels.map((level) => ({ ...line, level }));
    const shown = (level: LevelFilter) => entries.filter((l) => matchesFilters(l, { level, source: "app" })).map((l) => l.level);
    expect(shown("all")).toEqual(levels);
    expect(shown("error")).toEqual(["error"]);
    expect(shown("warn")).toEqual(["warn", "error"]);
    expect(shown("info")).toEqual(["info", "warn", "error"]);
    expect(shown("debug")).toEqual(["debug"]);
    expect(matchesFilters(line, { level: "all", source: "system" })).toBe(false);
    expect(matchesFilters({ ...line, origin: "system" }, { level: "all", source: "system" })).toBe(true);
  });

  it("exports each occurrence with its local ISO time, full target, level and plain fields", () => {
    const local = localIso(line.at);
    expect(new Date(local).toISOString()).toBe(line.at);
    const escaped = {
      ...line, text: "\x1b[31mupdate check failed\x1b[0m", level: "warn" as const,
      fields: [{ key: "error", value: "\x1b[2mGitHub answered 403\x1b[0m" }],
    };
    const expected = local + ' WARN lar::store_wiring: update check failed error="GitHub answered 403"\n';
    expect(cleanLogText([escaped, escaped])).toBe(expected + expected);
    expect(cleanLogText([{ service: "web", source: "stderr", text: "connection reset" }])).toBe("WARN web: connection reset\n");
  });
});
