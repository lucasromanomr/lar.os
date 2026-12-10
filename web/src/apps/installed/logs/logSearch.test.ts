import { describe, expect, it } from "vitest";
import type { LogLineDto } from "@/api/apps";
import { downloadText, highlight, matchingLines, services, stepMatch } from "./logSearch";

const line = (text: string, service = "web"): LogLineDto => ({ service, source: "stdout", text });

describe("log search", () => {
  it("finds lines ignoring case, and nothing for blank queries", () => {
    const lines = [line("GET /a 200"), line("error: timeout"), line("Retry after ERROR")];
    expect(matchingLines(lines, "error")).toEqual([1, 2]);
    expect(matchingLines(lines, "  ")).toEqual([]);
  });

  it("cuts a line around every occurrence", () => {
    expect(highlight("Error then error.", "error")).toEqual([
      { text: "Error", hit: true },
      { text: " then ", hit: false },
      { text: "error", hit: true },
      { text: ".", hit: false },
    ]);
    expect(highlight("plain", "")).toEqual([{ text: "plain", hit: false }]);
  });

  it("steps through matches both ways, wrapping", () => {
    expect(stepMatch(2, 3, 1)).toBe(0);
    expect(stepMatch(0, 3, -1)).toBe(2);
    expect(stepMatch(5, 0, 1)).toBe(0);
  });

  it("lists services and writes the download text", () => {
    expect(services([line("a", "web"), line("b", "db"), line("c", "web")])).toEqual(["db", "web"]);
    expect(downloadText([line("hi", "db")])).toBe("db | hi\n");
  });
});
