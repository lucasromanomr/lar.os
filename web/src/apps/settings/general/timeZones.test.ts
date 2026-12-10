import { describe, expect, it } from "vitest";
import { timeZoneOptions } from "./timeZones";

describe("timeZoneOptions", () => {
  it("adds UTC and the current zone once, sorted, with readable labels", () => {
    const options = timeZoneOptions("Etc/Custom", ["America/Sao_Paulo", "Europe/Lisbon", "UTC"]);
    expect(options.map((o) => o.value)).toEqual(["America/Sao_Paulo", "Etc/Custom", "Europe/Lisbon", "UTC"]);
    expect(options[0]?.label).toBe("America/Sao Paulo");
  });
});
