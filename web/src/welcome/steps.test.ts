// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { STEPS, nextStep, parseStep, previousStep, storeStep, storedStep } from "./steps";

describe("steps", () => {
  afterEach(() => storeStep(null));

  it("walks forward and back and stops at the ends", () => {
    expect(nextStep("language")).toBe("server");
    expect(nextStep("done")).toBe("done");
    expect(previousStep("server")).toBe("language");
    expect(previousStep("language")).toBe("language");
    expect(STEPS.at(-1)).toBe("done");
  });

  it("parses only known steps", () => {
    expect(parseStep("appearance")).toBe("appearance");
    expect(parseStep("admin")).toBeNull();
    expect(parseStep(null)).toBeNull();
  });

  it("remembers the step for this tab and forgets it at the end", () => {
    expect(storedStep()).toBeNull();
    storeStep("server");
    expect(storedStep()).toBe("server");
    storeStep(null);
    expect(storedStep()).toBeNull();
  });
});
