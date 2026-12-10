import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import { sharesErrorKey } from "../sharing/useShares";
import { changeErrorKey } from "./changeError";

describe("change error keys", () => {
  it("explain trial mode instead of a generic failure", () => {
    const trial = new ApiError(403, "trial_mode", "x");
    expect(changeErrorKey(trial)).toBe("errors.trialMode");
    expect(sharesErrorKey(trial)).toBe("errors.trialMode");
  });

  it("keep their own wording for other codes", () => {
    expect(changeErrorKey(new ApiError(409, "conflict", "x"))).toBe("settings.network.error.conflict");
    expect(sharesErrorKey(new ApiError(409, "conflict", "x"))).toBe("settings.sharing.error.nameTaken");
    expect(changeErrorKey(new Error("boom"))).toBe("settings.network.error.generic");
  });
});
