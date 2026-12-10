// The first-run wizard's steps and where the user is in them. The position survives a page
// reload (choosing a language reloads the page) in sessionStorage, and only for this tab.

export const STEPS = ["language", "server", "appearance", "done"] as const;
export type Step = (typeof STEPS)[number];

const KEY = "lar.welcome.step";

/** A stored value back to a step; anything unknown means the wizard is not running. */
export function parseStep(raw: string | null): Step | null {
  return STEPS.find((step) => step === raw) ?? null;
}

export function nextStep(step: Step): Step {
  return STEPS[Math.min(STEPS.indexOf(step) + 1, STEPS.length - 1)] ?? step;
}

export function previousStep(step: Step): Step {
  return STEPS[Math.max(STEPS.indexOf(step) - 1, 0)] ?? step;
}

/** Storage can be blocked; then the wizard simply ends on reload. */
function storage(): Storage | null {
  try {
    return globalThis.sessionStorage ?? null;
  } catch {
    return null;
  }
}

export function storedStep(): Step | null {
  try {
    return parseStep(storage()?.getItem(KEY) ?? null);
  } catch {
    return null;
  }
}

export function storeStep(step: Step | null): void {
  try {
    if (step) storage()?.setItem(KEY, step);
    else storage()?.removeItem(KEY);
  } catch {
    // Nothing to do: the wizard keeps working in this page.
  }
}
