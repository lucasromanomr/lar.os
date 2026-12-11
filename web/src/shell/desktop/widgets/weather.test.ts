import { describe, expect, it } from "vitest";
import { CloudMoon, CloudRain, Cloud, Sun } from "@/design/icons";
import { conditionIcon, conditionOf, degrees, upcomingHours, weekday } from "./weather";

describe("weather helpers", () => {
  it("draws each condition, with the moon at night", () => {
    expect(conditionIcon("clear", true)).toBe(Sun);
    expect(conditionIcon("partlyCloudy", false)).toBe(CloudMoon);
    expect(conditionIcon("rain", false)).toBe(CloudRain);
    expect(conditionIcon("volcano", true)).toBe(Cloud);
    expect(conditionOf("volcano")).toBe("cloudy");
  });

  it("keeps the hour under way and the next ones", () => {
    const hour = (at: string) => ({ at, temperatureC: 20, condition: "clear", isDay: true });
    const hours = ["2026-12-11T10:00:00Z", "2026-12-11T11:00:00Z", "2026-12-11T12:00:00Z", "2026-12-11T13:00:00Z"].map(hour);
    expect(upcomingHours(hours, new Date("2026-12-11T11:30:00Z"), 2).map((h) => h.at)).toEqual(["2026-12-11T11:00:00Z", "2026-12-11T12:00:00Z"]);
  });

  it("rounds degrees and names weekdays", () => {
    expect(degrees(23.6)).toBe("24°");
    expect(degrees(-0.4)).toBe("0°");
    expect(weekday("2026-12-11", "en")).toBe("Fri");
  });
});
