import { describe, expect, it } from "vitest";
import { deviceTimezone, timezoneLabel, timezoneList } from "./timezones";

describe("timezones", () => {
  it("lists the browser's zones and always includes the current one", () => {
    const list = timezoneList("America/Sao_Paulo");
    expect(list).toContain("America/Sao_Paulo");
    expect(timezoneList("Mars/Base")).toContain("Mars/Base");
    expect(timezoneList("America/Sao_Paulo")).toContain("UTC");
    expect(timezoneList("UTC").filter((zone) => zone === "UTC")).toHaveLength(1);
  });

  it("reads the device zone and makes names readable", () => {
    expect(deviceTimezone()).toMatch(/\w/);
    expect(timezoneLabel("America/Sao_Paulo")).toBe("America / Sao Paulo");
  });
});
