import { describe, expect, it } from "vitest";
import { waitForRestart } from "./waitForRestart";

/** A server that answers as `answers` says, one per check, and stays on the last one. */
function server(answers: boolean[]) {
  let checks = 0;
  return {
    reachable: () => Promise.resolve(answers[Math.min(checks++, answers.length - 1)] ?? false),
    checks: () => checks,
  };
}

const fast = { sleep: () => Promise.resolve(), intervalMs: 1000, limitMs: 10_000 };

describe("waitForRestart", () => {
  it("is back only after it went away", async () => {
    const s = server([true, true, false, false, true]);
    expect(await waitForRestart({ ...fast, reachable: s.reachable })).toBe(true);
    expect(s.checks()).toBe(5);
  });

  it("gives up when the server never goes away", async () => {
    const s = server([true]);
    expect(await waitForRestart({ ...fast, reachable: s.reachable })).toBe(false);
    expect(s.checks()).toBe(10);
  });

  it("gives up when the server never comes back", async () => {
    expect(await waitForRestart({ ...fast, reachable: server([false]).reachable })).toBe(false);
  });
});
