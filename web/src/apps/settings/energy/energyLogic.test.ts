import { describe, expect, it } from "vitest";
import { energyBars, formatKwh, formatMoney, formatWatts, parseCurrency, parseTariff, sourceNoteKey } from "./energyLogic";

describe("energyBars", () => {
  it("labels hours, weekdays and months", () => {
    const day = energyBars("day", [{ start: "2026-12-10T14:00:00Z", kwh: 0.01 }], "en-GB", 0);
    expect(day[0]).toEqual({ label: "14", description: "14:00", value: 0.01 });
    expect(energyBars("week", [{ start: "2026-12-07T00:00:00Z", kwh: 1 }], "en-GB", 0)[0]?.label).toBe("Mon");
    expect(energyBars("year", [{ start: "2026-12-01T00:00:00Z", kwh: 1 }], "pt-BR", 0)[0]?.description).toMatch(/dezembro/);
  });

  it("names buckets in the server's calendar", () => {
    // A São Paulo server starts December at 03:00 UTC; a UTC server at 00:00 UTC, whatever the browser's zone.
    expect(energyBars("year", [{ start: "2026-12-01T03:00:00Z", kwh: 1 }], "en-GB", -3 * 3600)[0]?.label).toBe("Dec");
    expect(energyBars("year", [{ start: "2026-12-01T00:00:00Z", kwh: 1 }], "en-GB", 0)[0]?.label).toBe("Dec");
    expect(energyBars("week", [{ start: "2026-12-06T18:30:00Z", kwh: 1 }], "en-GB", 5.5 * 3600)[0]?.label).toBe("Mon");
  });
});

describe("numbers", () => {
  it("formats energy, power and money", () => {
    expect(formatKwh(0.1523, "en")).toBe("0.152 kWh");
    expect(formatKwh(12.34, "pt-BR")).toBe("12,3 kWh");
    expect(formatWatts(6.42, "en")).toBe("6.4 W");
    expect(formatMoney(0.82, "BRL", "pt-BR")).toMatch(/R\$\s?0,82/);
    expect(formatMoney(1.5, "ZZZ1", "en")).toBe("1.50 ZZZ1");
  });
});

describe("sourceNoteKey", () => {
  it("says what the reading covers", () => {
    expect(sourceNoteKey("estimate", false)).toBe("settings.energy.source.estimate");
    expect(sourceNoteKey("piPmic", false)).toBe("settings.energy.source.piPmic");
    expect(sourceNoteKey("rapl", false)).toBe("settings.energy.source.rapl");
    expect(sourceNoteKey("piPmic", true)).toBe("settings.energy.source.full");
  });
});

describe("tariff fields", () => {
  it("accepts 0..100 with comma or dot", () => {
    expect(parseTariff("0,85")).toBe(0.85);
    expect(parseTariff("100")).toBe(100);
    expect(parseTariff("101")).toBeNull();
    expect(parseTariff("")).toBeNull();
    expect(parseTariff("-1")).toBeNull();
  });

  it("accepts three-letter currencies", () => {
    expect(parseCurrency(" brl ")).toBe("BRL");
    expect(parseCurrency("R$")).toBeNull();
  });
});
