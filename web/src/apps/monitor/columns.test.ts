import { describe, expect, it } from "vitest";
import { APP_COLUMNS, DEFAULT_COLUMNS, parseColumns, toggleColumn } from "./columns";

describe("parseColumns", () => {
  it("falls back to the defaults for missing or broken data", () => {
    expect(parseColumns(null)).toEqual(DEFAULT_COLUMNS);
    expect(parseColumns("{nope")).toEqual(DEFAULT_COLUMNS);
    expect(parseColumns('{"apps":"cpu"}').apps).toEqual(DEFAULT_COLUMNS.apps);
  });

  it("keeps known columns in table order and allows none", () => {
    const parsed = parseColumns('{"apps":["upload","bogus","cpu"],"processes":[]}');
    expect(parsed.apps).toEqual(["cpu", "upload"]);
    expect(parsed.processes).toEqual([]);
  });
});

describe("toggleColumn", () => {
  it("adds a column at its place and removes it again", () => {
    const shown = toggleColumn(APP_COLUMNS, ["cpu", "upload"], "download");
    expect(shown).toEqual(["cpu", "download", "upload"]);
    expect(toggleColumn(APP_COLUMNS, shown, "cpu")).toEqual(["download", "upload"]);
  });
});
