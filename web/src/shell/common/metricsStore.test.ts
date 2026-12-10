import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { subscribeMetrics } from "@/api/client";
import type { SystemMetrics } from "@/api/contracts";
import { HISTORY_SIZE, getFailing, getSamples, subscribe } from "./metricsStore";

vi.mock("@/api/client", () => ({ subscribeMetrics: vi.fn() }));

let push: (m: SystemMetrics) => void = () => {};
let fail: () => void = () => {};
const stop = vi.fn();

beforeEach(() => {
  vi.mocked(subscribeMetrics).mockImplementation((onMetrics, onFailure = () => {}) => {
    push = onMetrics;
    fail = onFailure;
    return stop;
  });
});
afterEach(() => vi.clearAllMocks());

const sample = (n: number) => ({ cpuPercent: n }) as unknown as SystemMetrics;

describe("metricsStore", () => {
  it("opens one stream for every subscriber and closes it with the last", () => {
    const a = subscribe(vi.fn());
    const b = subscribe(vi.fn());
    expect(subscribeMetrics).toHaveBeenCalledOnce();
    a();
    expect(stop).not.toHaveBeenCalled();
    b();
    expect(stop).toHaveBeenCalledOnce();
    subscribe(vi.fn())();
    expect(subscribeMetrics).toHaveBeenCalledTimes(2);
  });

  it("keeps the last samples for charts and notifies on each", () => {
    const listener = vi.fn();
    const off = subscribe(listener);
    for (let n = 0; n < HISTORY_SIZE + 5; n++) push(sample(n));
    expect(getSamples()).toHaveLength(HISTORY_SIZE);
    expect(getSamples()[0]).toEqual(sample(5));
    expect(listener).toHaveBeenCalledTimes(HISTORY_SIZE + 5);
    off();
  });

  it("flags failures once until the next sample, and forgets them when nobody listens", () => {
    const listener = vi.fn();
    const off = subscribe(listener);
    fail();
    fail();
    expect(getFailing()).toBe(true);
    expect(listener).toHaveBeenCalledOnce();
    push(sample(1));
    expect(getFailing()).toBe(false);
    fail();
    off();
    expect(getFailing()).toBe(false);
  });
});
