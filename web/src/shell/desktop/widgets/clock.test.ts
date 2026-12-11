import { describe, expect, it } from "vitest";
import { cityName, handAngles, offsetLabel, wallTime, zoneOffset } from "./clock";

describe("handAngles", () => {
  it("points every hand at 12 at midnight and noon", () => {
    expect(handAngles(0, 0, 0)).toEqual({ hour: 0, minute: 0, second: 0 });
    expect(handAngles(12, 0, 0).hour).toBe(0);
  });

  it("moves the hour hand between hours with the minutes", () => {
    expect(handAngles(3, 30, 0)).toEqual({ hour: 105, minute: 180, second: 0 });
    expect(handAngles(15, 0, 45).second).toBe(270);
  });
});

describe("time zones", () => {
  const date = new Date("2026-07-01T12:00:00Z");

  it("reads the wall time of a zone", () => {
    expect(wallTime(date, "Asia/Tokyo")).toEqual({ hours: 21, minutes: 0, seconds: 0 });
    expect(wallTime(date, "UTC").hours).toBe(12);
  });

  it("knows each zone's offset from UTC, half hours included", () => {
    expect(zoneOffset(date, "America/Sao_Paulo")).toBe(-180);
    expect(zoneOffset(date, "Asia/Kolkata")).toBe(330);
    expect(zoneOffset(date, "UTC")).toBe(0);
  });

  it("labels the difference from local time", () => {
    expect(offsetLabel(date, "Europe/Lisbon", "America/Sao_Paulo")).toBe("+4 h");
    expect(offsetLabel(date, "America/New_York", "Europe/Lisbon")).toBe("−5 h");
    expect(offsetLabel(date, "Asia/Kolkata", "UTC")).toBe("+5 h 30");
    expect(offsetLabel(date, "UTC", "UTC")).toBe("");
  });

  it("names the city of a zone", () => {
    expect(cityName("America/Sao_Paulo")).toBe("Sao Paulo");
    expect(cityName("America/Argentina/Buenos_Aires")).toBe("Buenos Aires");
    expect(cityName("UTC")).toBe("UTC");
  });
});
