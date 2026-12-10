import { describe, expect, it } from "vitest";
import type { SystemMetrics } from "@/api/contracts";
import { rxOf, txOf } from "./series";

const m = {
  network: [
    { interface: "eth0", rxBytesPerSec: 100, txBytesPerSec: 5 },
    { interface: "wlan0", rxBytesPerSec: 50, txBytesPerSec: 1 },
  ],
} as SystemMetrics;

describe("network totals", () => {
  it("sums every interface", () => {
    expect(rxOf(m)).toBe(150);
    expect(txOf(m)).toBe(6);
  });
});
