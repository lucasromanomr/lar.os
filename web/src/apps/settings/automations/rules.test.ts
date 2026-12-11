import { describe, expect, it } from "vitest";
import { EMPTY_AUTOMATION, automationInput, describeAutomation } from "./rules";

describe("automationInput", () => {
  it("builds a daily restart", () => {
    const input = automationInput({ ...EMPTY_AUTOMATION, name: " Night ", time: "04:30", days: "weekdays", then: "restart", target: "immich" });
    expect(input).toEqual({ name: "Night", trigger: { kind: "daily", minute: 270, days: 31 }, action: { kind: "restart", app: "immich" } });
  });

  it("waits for what each kind needs", () => {
    expect(automationInput({ ...EMPTY_AUTOMATION, name: "" })).toBeNull();
    expect(automationInput({ ...EMPTY_AUTOMATION, name: "x", when: "every", hours: "six" })).toBeNull();
    expect(automationInput({ ...EMPTY_AUTOMATION, name: "x", when: "appDown", watched: "" })).toBeNull();
    expect(automationInput({ ...EMPTY_AUTOMATION, name: "x", then: "stop", target: "" })).toBeNull();
    expect(automationInput({ ...EMPTY_AUTOMATION, name: "x", when: "above", limit: "72,5", minutes: "3" })?.trigger)
      .toEqual({ kind: "above", metric: "cpu", limit: 72.5, minutes: 3 });
  });
});

describe("describeAutomation", () => {
  it("puts the rule in words", () => {
    const text = describeAutomation(
      { id: 1, name: "n", enabled: true, last: null, trigger: { kind: "above", metric: "temperature", limit: 70, minutes: 5 }, action: { kind: "restart", app: "immich" } },
      () => "Immich",
    );
    expect(text).toBe("Temperature above 70 °C for 5 min → restart Immich");
  });
});
