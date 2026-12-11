/** How the wait checks the server: how often and for how long in all. */
export type RestartWait = {
  /** Whether the server answers right now. */
  reachable: () => Promise<boolean>;
  sleep: (ms: number) => Promise<void>;
  intervalMs: number;
  /** Gives up after this long. */
  limitMs: number;
};

/**
 * Waits for the server to go away and come back. Answers that arrive before it went away do not
 * count: the server still stops the apps for a while before it restarts. Resolves `true` once it
 * is back, `false` when `limitMs` ran out first.
 */
export async function waitForRestart({ reachable, sleep, intervalMs, limitMs }: RestartWait): Promise<boolean> {
  let wentAway = false;
  for (let waited = 0; waited < limitMs; waited += intervalMs) {
    await sleep(intervalMs);
    const up = await reachable();
    if (!up) wentAway = true;
    else if (wentAway) return true;
  }
  return false;
}
