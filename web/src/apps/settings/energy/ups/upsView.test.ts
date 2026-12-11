import { describe, expect, it } from "vitest";
import type { UpsReadingDto } from "@/api/generated/UpsReadingDto";
import { runtimeText, upsBadge, upsSubtitle } from "./upsView";

const ups: UpsReadingDto = { name: "lar", model: null, onBattery: false, lowBattery: false, charging: false, charge: 87, runtimeSeconds: 3900, load: null };

describe("upsView", () => {
  it("picks the badge", () => {
    expect(upsBadge(ups).tone).toBe("success");
    expect(upsBadge({ ...ups, onBattery: true }).tone).toBe("warning");
    expect(upsBadge({ ...ups, onBattery: true, lowBattery: true }).tone).toBe("danger");
  });

  it("words what the UPS reports", () => {
    expect(runtimeText(40)).toBe("40 s");
    expect(runtimeText(720)).toBe("12 min");
    expect(runtimeText(3900)).toBe("1 h 5 min");
    expect(upsSubtitle(ups)).toBe("87% charged · about 1 h 5 min");
    expect(upsSubtitle({ ...ups, charge: null, runtimeSeconds: null })).toBe("");
  });
});
