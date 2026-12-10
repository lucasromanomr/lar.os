import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import { errorMessageKey } from "./errorMessage";

describe("errorMessageKey", () => {
  it("maps known codes", () => {
    expect(errorMessageKey(new ApiError(409, "conflict", "busy"))).toBe("settings.error.conflict");
    expect(errorMessageKey(new ApiError(0, "network", "offline"))).toBe("settings.error.network");
    expect(errorMessageKey(new ApiError(403, "trial_mode", "trial"))).toBe("errors.trialMode");
  });

  it("falls back to a generic message", () => {
    expect(errorMessageKey(new ApiError(500, "internal", "boom"))).toBe("settings.error.generic");
    expect(errorMessageKey(new Error("x"))).toBe("settings.error.generic");
  });
});
