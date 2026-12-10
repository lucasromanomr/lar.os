import { describe, expect, it } from "vitest";
import { ApiError } from "./client";
import { apiErrorKey } from "./errorKey";

describe("apiErrorKey", () => {
  const own = { invalid: "welcome.server.invalid" } as const;

  it("prefers the screen's own wording, then the shared one, then the fallback", () => {
    expect(apiErrorKey(new ApiError(400, "invalid", "x"), own, "welcome.error")).toBe("welcome.server.invalid");
    expect(apiErrorKey(new ApiError(403, "trial_mode", "x"), own, "welcome.error")).toBe("errors.trialMode");
    expect(apiErrorKey(new ApiError(500, "internal", "x"), own, "welcome.error")).toBe("welcome.error");
    expect(apiErrorKey(new TypeError("offline"), own, "welcome.error")).toBe("welcome.error");
  });
});
