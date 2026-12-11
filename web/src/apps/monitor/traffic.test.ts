import { describe, expect, it } from "vitest";
import { rateOf } from "./traffic";

describe("rateOf", () => {
  it("divides the bytes moved by the time between readings", () => {
    expect(rateOf({ rxBytes: 1_000, txBytes: 100 }, { rxBytes: 7_000, txBytes: 400 }, 3)).toEqual({ down: 2_000, up: 100 });
  });

  it("is unknown without two readings, without time or after a restart", () => {
    const totals = { rxBytes: 10, txBytes: 10 };
    expect(rateOf(undefined, totals, 3)).toBeNull();
    expect(rateOf(totals, null, 3)).toBeNull();
    expect(rateOf(totals, totals, 0)).toBeNull();
    expect(rateOf(totals, { rxBytes: 2, txBytes: 50 }, 3)).toBeNull();
  });
});
